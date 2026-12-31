//! The upstream MCP server pctx connects to: the fixtures' `ledger` tools (`pctx_fixtures::ledger`).
//! Served over HTTP in-process, or over stdio as `pctx-integration stdio-upstream`.

use std::sync::Arc;

use pctx_fixtures::ledger;
use rmcp::{
    ErrorData, RoleServer, ServerHandler, ServiceExt,
    model::{
        CallToolRequestParams, CallToolResult, Content, ListToolsResult, PaginatedRequestParams,
        ServerCapabilities, ServerInfo, Tool,
    },
    service::RequestContext,
    transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
    },
};
use serde_json::Value;

#[derive(Clone)]
struct Ledger;

impl ServerHandler for Ledger {
    fn get_info(&self) -> ServerInfo {
        ServerInfo::new(ServerCapabilities::builder().enable_tools().build())
    }

    #[allow(clippy::unused_async_trait_impl, reason = "the trait method is async")]
    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(
            ledger::tools()
                .into_iter()
                .map(|t| {
                    let schema = t.input_schema.as_object().cloned().unwrap_or_default();
                    Tool::new(t.name, t.description, Arc::new(schema))
                })
                .collect(),
        ))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, ErrorData> {
        let args = Value::Object(request.arguments.unwrap_or_default());
        Ok(match ledger::call(&request.name, &args).await {
            Ok(value) => CallToolResult::success(vec![Content::text(value.to_string())]),
            Err(message) => CallToolResult::error(vec![Content::text(message)]),
        })
    }
}

/// Serves the upstream on a free local port and returns its MCP URL.
pub(crate) async fn serve_http() -> anyhow::Result<String> {
    let service = StreamableHttpService::new(
        || Ok(Ledger),
        Arc::new(LocalSessionManager::default()),
        StreamableHttpServerConfig::default(),
    );
    let router = axum::Router::new().nest_service("/mcp", service);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    tokio::spawn(async move { axum::serve(listener, router).await });
    Ok(format!("http://{addr}/mcp"))
}

/// Serves the upstream on stdin and stdout until the client disconnects.
pub(crate) async fn serve_stdio() -> anyhow::Result<()> {
    Ledger
        .serve(rmcp::transport::stdio())
        .await?
        .waiting()
        .await?;
    Ok(())
}
