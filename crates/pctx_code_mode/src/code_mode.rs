use pctx_codegen::{Tool, ToolSet};
use pctx_config::{ToolDisclosure, server::ServerConfig};
use pctx_registry::PctxRegistry;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};
use tracing::{debug, info, instrument, trace, warn};

use crate::{
    Error, Result,
    model::{
        CallbackConfig, CallbackReport, CallbackWarning, ExecuteTypescriptOutput, FailedCallback,
        FunctionDetails, GetFunctionDetailsInput, GetFunctionDetailsOutput, ListFunctionsOutput,
        ListedFunction,
    },
};

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct CodeMode {
    // Codegen interfaces
    tool_sets: Vec<pctx_codegen::ToolSet>,

    // configurations
    servers: Vec<ServerConfig>,
    callbacks: Vec<CallbackConfig>,
}

impl CodeMode {
    // --------------- Builder functions ---------------

    /// Builder form of [`Self::add_server`].
    ///
    /// # Errors
    ///
    /// See [`Self::add_server`].
    pub async fn with_server(mut self, server: &ServerConfig) -> Result<Self> {
        self.add_server(server).await?;
        Ok(self)
    }

    /// Builder form of [`Self::add_servers`].
    ///
    /// # Errors
    ///
    /// See [`Self::add_servers`].
    pub async fn with_servers<'a>(
        mut self,
        servers: impl IntoIterator<Item = &'a ServerConfig>,
        timeout_secs: u64,
    ) -> Result<Self> {
        self.add_servers(servers, timeout_secs).await?;
        Ok(self)
    }

    /// Builder form of [`Self::add_callback`].
    ///
    /// # Errors
    ///
    /// See [`Self::add_callback`].
    pub fn with_callback(mut self, callback: &CallbackConfig) -> Result<Self> {
        self.add_callback(callback)?;
        Ok(self)
    }

    /// Register a batch of callback tools, returning the [`CallbackReport`]
    /// alongside the updated `CodeMode`.
    ///
    /// Registration is per-tool and never fails the batch, so this is
    /// infallible; inspect the report to see what was dropped or degraded.
    pub fn with_callbacks<'a>(
        mut self,
        callbacks: impl IntoIterator<Item = &'a CallbackConfig>,
    ) -> (Self, CallbackReport) {
        let report = self.add_callbacks(callbacks);
        (self, report)
    }

    // --------------- Registrations functions ---------------

    /// Connects to an MCP server and registers its tools, with a 30 s timeout.
    ///
    /// # Errors
    ///
    /// See [`Self::add_servers`].
    pub async fn add_server(&mut self, server: &ServerConfig) -> Result<()> {
        self.add_servers([server], 30).await?;
        Ok(())
    }

    /// Connects to MCP servers in parallel and registers their tools.
    ///
    /// # Errors
    ///
    /// Returns an error if any server fails to connect or list its tools, or takes longer than
    /// `timeout_secs`.
    pub async fn add_servers<'a>(
        &mut self,
        servers: impl IntoIterator<Item = &'a ServerConfig>,
        timeout_secs: u64,
    ) -> Result<()> {
        let timeout = Duration::from_secs(timeout_secs);
        let mut tasks = vec![];
        for server in servers {
            let server = server.clone();
            let task = tokio::spawn(async move {
                let result = tokio::time::timeout(timeout, Self::server_to_toolset(&server)).await;

                match result {
                    Ok(Ok(tool_set)) => Ok(tool_set),
                    Ok(Err(e)) => Err(e),
                    Err(_) => Err(Error::Message(format!(
                        "Registration timed out after {}s for MCP server {} ({})",
                        timeout.as_secs(),
                        server.name,
                        server.display_target()
                    ))),
                }
            });

            tasks.push(task);
        }

        // join and unpack results
        let joined_results = futures::future::join_all(tasks).await;
        let mut results = vec![];
        for result in joined_results {
            results.push(result.map_err(|e| {
                Error::Message(format!("Failed joining parallel MCP registration: {e:?}"))
            })??);
        }

        // check for ToolSet conflicts & add to self
        for (tool_set, server_cfg) in results {
            self.add_tool_set(tool_set)?;
            self.servers.push(server_cfg);
        }

        Ok(())
    }

    async fn server_to_toolset(server: &ServerConfig) -> Result<(ToolSet, ServerConfig)> {
        // Connect to the MCP server (this is the slow operation)
        debug!(
            "Connecting to MCP server '{}'({})...",
            &server.name,
            server.display_target()
        );
        let mcp_client = server.connect().await?;

        debug!(
            "Successfully connected to '{}', listing tools...",
            server.name
        );

        // List all tools (another potentially slow operation)
        let listed_tools = mcp_client.list_all_tools().await?;
        debug!("Found {} tools from '{}'", listed_tools.len(), server.name);

        // Convert MCP tools to pctx tools
        let mut tools = vec![];
        for mcp_tool in &listed_tools {
            let input_schema =
                serde_json::from_value::<pctx_codegen::RootSchema>(json!(mcp_tool.input_schema))
                    .map_err(|e| {
                        Error::Message(format!(
                            "Failed parsing inputSchema as json schema for tool `{}`: {e}",
                            mcp_tool.name
                        ))
                    })?;
            let output_schema = if let Some(o) = &mcp_tool.output_schema {
                Some(
                    serde_json::from_value::<pctx_codegen::RootSchema>(json!(o)).map_err(|e| {
                        Error::Message(format!(
                            "Failed parsing outputSchema as json schema for tool `{}`: {e}",
                            mcp_tool.name
                        ))
                    })?,
                )
            } else {
                None
            };

            tools.push(Tool::new(
                &mcp_tool.name,
                mcp_tool.description.clone().map(String::from),
                Some(input_schema),
                output_schema,
            ));
        }

        let description = mcp_client
            .peer_info()
            .and_then(|p| p.server_info.title.clone())
            .unwrap_or(format!("MCP server at {}", server.display_target()));

        let tool_set = ToolSet::new(Some(server.name.clone()), &description, tools);

        info!(
            "Successfully initialized MCP server '{}' with {} tools",
            server.name,
            tool_set.tools.len()
        );

        Ok((tool_set, server.clone()))
    }

    /// Register a batch of callback tools, isolating per-tool failures.
    ///
    /// Each tool is registered independently. A tool that cannot be registered
    /// (name clash, unparseable schema) is skipped and recorded in the returned
    /// [`CallbackReport`] without affecting the rest of the batch. A tool that
    /// registers in a degraded form (types codegen could not express, so `any`)
    /// is recorded in the report's `warnings`.
    pub fn add_callbacks<'a>(
        &mut self,
        callbacks: impl IntoIterator<Item = &'a CallbackConfig>,
    ) -> CallbackReport {
        let mut report = CallbackReport::default();
        for callback in callbacks {
            match self.add_callback(callback) {
                Ok(degraded) => {
                    report.registered.push(callback.id());
                    report
                        .warnings
                        .extend(degraded.into_iter().map(|reason| CallbackWarning {
                            id: callback.id(),
                            reason,
                        }));
                }
                Err(e) => {
                    warn!(
                        tool = %callback.id(),
                        error = %e,
                        "code mode: skipping tool that failed to register",
                    );
                    report.failed.push(FailedCallback {
                        id: callback.id(),
                        reason: e.to_string(),
                    });
                }
            }
        }
        report
    }

    /// Generates a Tool and adds it to the correct Toolset from the given callback config.
    ///
    /// Returns the reasons, if any, the tool's types had to be degraded to `any`
    /// — the tool is still registered and callable.
    ///
    /// # Errors
    ///
    /// Returns an error if the tool set already has a tool with this name, or the callback's
    /// input or output schema isn't valid JSON Schema.
    pub fn add_callback(&mut self, callback: &CallbackConfig) -> Result<Vec<String>> {
        debug!(callback =? callback.id(), "Adding callback tool {}", callback.id());

        // find the correct toolset & check for clashes
        let idx = self
            .tool_sets
            .iter()
            .position(|s| s.name == callback.namespace)
            .unwrap_or_else(|| {
                let idx = self.tool_sets.len();
                self.tool_sets
                    .push(ToolSet::new(callback.namespace.clone(), "", vec![]));
                idx
            });
        let tool_set = &mut self.tool_sets[idx];

        if tool_set.tools.iter().any(|t| t.name == callback.name) {
            return Err(Error::Message(format!(
                "ToolSet `{}` already has a tool with name `{}`. Tool names must be unique within tool sets",
                tool_set.name.as_deref().unwrap_or_default(),
                callback.name
            )));
        }

        // convert callback config into tool
        let input_schema = serde_json::from_value::<Option<pctx_codegen::RootSchema>>(json!(
            &callback.input_schema
        ))
        .map_err(|e| {
            Error::Message(format!(
                "Failed parsing inputSchema as json schema for tool `{}`: {e}",
                callback.name
            ))
        })?;
        let output_schema = if let Some(o) = &callback.output_schema {
            Some(
                serde_json::from_value::<pctx_codegen::RootSchema>(json!(o)).map_err(|e| {
                    Error::Message(format!(
                        "Failed parsing outputSchema as json schema for tool `{}`: {e}",
                        callback.name
                    ))
                })?,
            )
        } else {
            None
        };
        let tool = Tool::new(
            &callback.name,
            callback.description.clone(),
            input_schema,
            output_schema,
        );
        let degraded = tool.degraded_types().to_vec();

        // add tool & it's configuration
        tool_set.tools.push(tool);
        self.callbacks.push(callback.clone());

        Ok(degraded)
    }

    /// Adds a tool set.
    ///
    /// # Errors
    ///
    /// Returns an error if a tool set with the same name already exists.
    pub fn add_tool_set(&mut self, tool_set: ToolSet) -> Result<()> {
        if self.tool_sets.iter().any(|t| t.name == tool_set.name) {
            return Err(Error::Message(format!(
                "CodeMode already has ToolSet with name: {}",
                tool_set.name.unwrap_or_default()
            )));
        }

        self.tool_sets.push(tool_set);

        Ok(())
    }

    // --------------- Accessor functions ---------------

    /// Returns an immutable reference to the registered `ToolSets`
    pub fn tool_sets(&self) -> &[pctx_codegen::ToolSet] {
        &self.tool_sets
    }

    /// Returns an immutable reference to the registered `ToolSets`
    /// representing upstream servers
    pub fn server_tool_sets(&self) -> Vec<(&ServerConfig, &pctx_codegen::ToolSet)> {
        // let server_names: Vec<&str> = self.servers.iter().map(|s| s.0.name.as_str()).collect();
        self.tool_sets
            .iter()
            .filter_map(|ts| {
                self.servers
                    .iter()
                    .find(|s| Some(s.name.as_str()) == ts.name.as_deref())
                    .map(|server_cfg| (server_cfg, ts))
                // ts.name
                //     .as_deref()
                //     .is_some_and(|n| server_names.contains(&n))
            })
            .collect()
    }

    /// Returns an immutable reference to the registered server configurations
    pub fn servers(&self) -> &[ServerConfig] {
        &self.servers
    }

    /// Returns an immutable reference to the registered callback configurations
    pub fn callbacks(&self) -> &[CallbackConfig] {
        &self.callbacks
    }

    // --------------- Utilities ---------------
    /// Builds a registry with every registered MCP server.
    ///
    /// # Errors
    ///
    /// Returns an error if two servers have the same name or register the same tool id.
    pub fn default_registry(&self) -> Result<PctxRegistry> {
        let registry = PctxRegistry::default();

        for (cfg, tool_set) in self.server_tool_sets() {
            let tool_names: Vec<String> = tool_set.tools.iter().map(|t| t.name.clone()).collect();
            registry.add_mcp(&tool_names, cfg.clone())?;
        }
        Ok(registry)
    }

    // --------------- Code-Mode Tools ---------------

    /// Returns internal tool sets as minimal code interfaces
    pub fn list_functions(&self) -> ListFunctionsOutput {
        let mut namespaces = vec![];
        let mut functions = vec![];

        for tool_set in &self.tool_sets {
            if tool_set.tools.is_empty() {
                // skip sets with no tools
                continue;
            }

            namespaces.push(tool_set.ts_namespace_declaration(false));

            functions.extend(tool_set.tools.iter().map(|t| ListedFunction {
                namespace: tool_set.pascal_namespace(),
                name: t.fn_name.clone(),
                description: t.description.clone(),
            }));
        }

        ListFunctionsOutput {
            code: pctx_codegen::format::format_d_ts(&namespaces.join("\n\n")),
            functions,
        }
    }

    /// Gets the full typed interface for the requested functions
    pub fn get_function_details(
        &self,
        input: &GetFunctionDetailsInput,
    ) -> GetFunctionDetailsOutput {
        // sort by mod
        let mut by_mod: HashMap<String, HashSet<String>> = HashMap::default();
        for fn_id in &input.functions {
            by_mod
                .entry(fn_id.mod_name.clone())
                .or_default()
                .insert(fn_id.fn_name.clone());
        }

        let mut namespaces = vec![];
        let mut functions = vec![];

        for tool_set in &self.tool_sets {
            if let Some(fn_names) = by_mod.get(&tool_set.pascal_namespace()) {
                // filter tools based on requested fn names
                let tools: Vec<&pctx_codegen::Tool> = tool_set
                    .tools
                    .iter()
                    .filter(|t| fn_names.contains(&t.fn_name))
                    .collect();

                if !tools.is_empty() {
                    // code definition
                    let fn_details: Vec<String> =
                        tools.iter().map(|t| t.ts_fn_signature(true)).collect();
                    namespaces.push(tool_set.ts_wrap_with_namespace(&fn_details.join("\n\n")));

                    // struct output
                    functions.extend(tools.iter().map(|t| FunctionDetails {
                        listed: ListedFunction {
                            namespace: tool_set.pascal_namespace(),
                            name: t.fn_name.clone(),
                            description: t.description.clone(),
                        },
                        input_type: t.input_signature().unwrap_or_default(),
                        output_type: t.output_signature(),
                        types: t.types(),
                    }));
                }
            }
        }

        let code = if namespaces.is_empty() {
            "// No namespaces/functions match the request".to_string()
        } else {
            pctx_codegen::format::format_d_ts(&namespaces.join("\n\n"))
        };

        GetFunctionDetailsOutput { functions, code }
    }

    /// The script `execute_typescript` runs under [`ToolDisclosure::Catalog`]: `code`, then every
    /// tool set as a namespace of functions, then the call to `run()`.
    #[must_use]
    pub fn catalog_script(&self, code: &str) -> String {
        let namespaces: Vec<String> = self
            .tool_sets
            .iter()
            .filter_map(|s| {
                if s.tools.is_empty() {
                    None
                } else {
                    Some(s.ts_namespace_impl())
                }
            })
            .collect();

        format!(
            "{code}\n\n{namespaces}\n\nexport default await run();",
            namespaces = pctx_codegen::format::format_ts(&namespaces.join("\n\n")),
        )
    }

    /// The script `execute_typescript` runs under [`ToolDisclosure::Sidecar`]: `code`, then the
    /// `InvokeMap` of every tool with the `invoke` function and the tools' types, then the call
    /// to `run()`.
    #[must_use]
    pub fn sidecar_script(&self, code: &str) -> String {
        let invoke_map_entries: Vec<String> = self
            .tool_sets
            .iter()
            .flat_map(|ts| {
                ts.tools
                    .iter()
                    .map(|t| t.ts_invoke_map_entry(ts.name.as_deref()))
            })
            .collect();
        let types: Vec<String> = self
            .tool_sets
            .iter()
            .flat_map(|ts| {
                ts.tools.iter().filter_map(|t| {
                    let types = t.types();
                    if types.is_empty() { None } else { Some(types) }
                })
            })
            .collect();

        let invoke_interface = format!(
            r#"
                type InvokeMap = {{
                {invoke_map_entries}
                }};

                type InvokeCall<K extends keyof InvokeMap> = 
                undefined extends InvokeMap[K]["args"]
                    ? {{ name: K; arguments?: InvokeMap[K]["args"] }}
                    : {{ name: K; arguments: InvokeMap[K]["args"] }};

                async function invoke<K extends keyof InvokeMap>(call: InvokeCall<K>): Promise<InvokeMap[K]["returns"]> {{
                    return await invokeInternal(call);
                }}

                {types}
            "#,
            invoke_map_entries = invoke_map_entries.join("\n  "),
            types = types.join("\n\n")
        );
        format!(
            "{code}\n\n{invoke_interface}\n\nexport default await run();",
            invoke_interface = pctx_codegen::format::format_ts(&invoke_interface)
        )
    }

    /// Execute TypeScript code with access to registered tools
    ///
    /// # Errors
    ///
    /// Returns an error if the default registry can't be built, or `registry` is missing tools
    /// that code mode has registered.
    #[instrument(skip(self, registry, code), err)]
    pub async fn execute_typescript(
        &self,
        code: &str,
        disclosure: ToolDisclosure,
        registry: Option<PctxRegistry>,
    ) -> Result<ExecuteTypescriptOutput> {
        let registry: PctxRegistry = if let Some(r) = registry {
            r
        } else {
            self.default_registry()?
        };

        let timer = std::time::Instant::now();
        info!(
            code_length = code.len(),
            disclosure = ?disclosure,
            actions = registry.ids().len(),
            "Executing TypeScript"
        );

        debug!(
            code_from_llm = %code,
            code_length = code.len(),
            callbacks =? registry.ids(),
            disclosure =? disclosure,
            "Received TypeScript code to execute"
        );

        // confirm all configured tool IDs the CodeMode interface have
        // registered actions
        let all_ids: Vec<String> = self
            .tool_sets
            .iter()
            .flat_map(pctx_codegen::ToolSet::tool_ids)
            .collect();
        let missing_ids: Vec<String> = all_ids
            .iter()
            .filter_map(|c| {
                if registry.has(c) {
                    None
                } else {
                    Some(c.clone())
                }
            })
            .collect();
        if !missing_ids.is_empty() {
            return Err(Error::Message(format!(
                "Registry missing ids: {missing_ids:?}"
            )));
        }

        let to_execute = match disclosure {
            ToolDisclosure::Catalog => self.catalog_script(code),
            ToolDisclosure::Sidecar => self.sidecar_script(code),
        };

        trace!("Executing TypeScript in sandbox:\n{to_execute}");

        let execution_res = pctx_executor::execute(
            &to_execute,
            pctx_executor::ExecuteOptions::new().with_registry(registry),
        )
        .await?;

        if execution_res.success {
            info!(
                duration_ms = timer.elapsed().as_millis(),
                trace_events = execution_res.trace.events.len(),
                "TypeScript execution succeeded"
            );
        } else {
            warn!(
                duration_ms = timer.elapsed().as_millis(),
                trace_events = execution_res.trace.events.len(),
                stderr = %execution_res.stderr,
                "TypeScript execution failed"
            );
        }

        let output = ExecuteTypescriptOutput {
            success: execution_res.success,
            stdout: execution_res.stdout,
            stderr: execution_res.stderr,
            output: execution_res.output,
            registry: execution_res.registry,
            trace: execution_res.trace,
        };

        debug!("TypeScript execution result:\n{output}");

        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::CallbackConfig;

    fn cb(name: &str) -> CallbackConfig {
        CallbackConfig {
            name: name.to_string(),
            namespace: Some("ns".to_string()),
            description: None,
            input_schema: None,
            output_schema: None,
        }
    }

    /// A failing tool in a batch is isolated: the others still register and the
    /// offender is reported rather than failing the call (pctx#119).
    #[test]
    fn add_callbacks_isolates_a_failing_tool() {
        let mut cm = CodeMode::default();
        // The second `dup` clashes with the first; `keep` is unrelated.
        let batch = vec![cb("keep"), cb("dup"), cb("dup")];

        let report = cm.add_callbacks(&batch);

        assert_eq!(report.registered, vec!["ns__keep", "ns__dup"]);
        assert_eq!(report.failed.len(), 1);
        assert_eq!(report.failed[0].id, "ns__dup");

        // The good tools are actually registered despite the clash.
        let names: Vec<String> = cm
            .tool_sets
            .iter()
            .flat_map(|ts| ts.tools.iter().map(|t| t.name.clone()))
            .collect();
        assert_eq!(names, vec!["keep".to_string(), "dup".to_string()]);
        assert!(report.warnings.is_empty());
    }

    /// A tool whose schema codegen can't express still registers, but the
    /// degradation is reported so a remote caller sees it too.
    #[test]
    fn add_callbacks_reports_degraded_types() {
        let mut cm = CodeMode::default();
        let mut degraded = cb("degraded");
        degraded.input_schema = Some(json!({
            "type": "object",
            "properties": { "x": { "$ref": "#/definitions/DoesNotExist" } }
        }));

        let report = cm.add_callbacks(&[cb("fine"), degraded]);

        assert_eq!(report.registered, vec!["ns__fine", "ns__degraded"]);
        assert!(report.failed.is_empty());
        assert_eq!(report.warnings.len(), 1);
        assert_eq!(report.warnings[0].id, "ns__degraded");
        assert!(report.warnings[0].reason.contains("degraded to `any`"));
    }
}
