//! The ways people set up and reach the MCP server: the config commands (`init`, `add`, `list`,
//! `remove`), then `pctx code-mode start` over HTTP (stateless and stateful) and over stdio in
//! sidecar mode, with one HTTP and one stdio upstream server.

use std::collections::BTreeSet;

use anyhow::{Context, ensure};
use serde_json::{Value, json};

use crate::{
    pctx::{self, Client, Pctx},
    report::Report,
    upstream,
};

/// Calls both upstream servers from one script (catalog: one namespace per server).
const BOTH_UPSTREAMS: &str = "async function run() {
  const [a, b] = await Promise.all([Ledger.add({ a: 1, b: 2 }), Tally.add({ a: 3, b: 4 })]);
  return `${a}+${b}`;
}";

/// The same in sidecar mode, which has no namespaces: tools are called through `invoke`.
const BOTH_UPSTREAMS_SIDECAR: &str = r#"async function run() {
  const [a, b] = await Promise.all([
    invoke({ name: "ledger__add", arguments: { a: 1, b: 2 } }),
    invoke({ name: "tally__add", arguments: { a: 3, b: 4 } }),
  ]);
  return `${a}+${b}`;
}"#;

pub(crate) async fn run(bin: &str) -> anyhow::Result<()> {
    let pctx = Pctx::new(bin)?;
    let url = upstream::serve_http().await?;
    let harness = std::env::current_exe()?;
    let harness = harness.to_str().context("non-UTF-8 path")?;
    let config = pctx.dir.join("pctx.json");
    let config_arg = config.to_str().context("non-UTF-8 path")?;
    let mut report = Report::default();

    // Configure the servers the way a user does.
    report
        .check("init creates a config", async {
            pctx.cli(&["code-mode", "init", "--yes", "--config", config_arg])
                .await?;
            ensure!(config.exists(), "no config written");
            Ok(())
        })
        .await;
    report
        .check("add an HTTP upstream", async {
            // --force: without it, `add` asks about authentication and fails with no terminal.
            pctx.cli(&[
                "code-mode",
                "add",
                "ledger",
                &url,
                "--force",
                "--config",
                config_arg,
            ])
            .await
            .map(drop)
        })
        .await;
    report
        .check("add a stdio upstream", async {
            pctx.cli(&[
                "code-mode",
                "add",
                "tally",
                "--command",
                harness,
                "--arg",
                "stdio-upstream",
                "--config",
                config_arg,
            ])
            .await
            .map(drop)
        })
        .await;
    report
        .check("list connects to both upstreams", async {
            let out = pctx
                .cli(&["code-mode", "list", "--config", config_arg])
                .await?;
            ensure!(
                out.contains("ledger") && out.contains("tally"),
                "both servers not listed:\n{out}"
            );
            Ok(())
        })
        .await;

    // MCP over HTTP, stateless (the default) and stateful.
    match pctx.http(&config, &[]).await {
        Ok(server) => match server.connect().await {
            Ok(client) => {
                report
                    .check("HTTP: lists the catalog tools", catalog_tools(&client))
                    .await;
                report
                    .check("HTTP: list_functions shows both upstreams", async {
                        let out =
                            pctx::text(&pctx::call(&client, "list_functions", json!({})).await?);
                        ensure!(
                            out.contains("Ledger") && out.contains("Tally"),
                            "missing a namespace:\n{out}"
                        );
                        Ok(())
                    })
                    .await;
                report
                    .check("HTTP: get_function_details describes a tool", async {
                        let args = json!({"functions": ["Ledger.add"]});
                        let out =
                            pctx::text(&pctx::call(&client, "get_function_details", args).await?);
                        ensure!(
                            out.contains("add") && out.contains("number"),
                            "unexpected details:\n{out}"
                        );
                        Ok(())
                    })
                    .await;
                report
                    .check(
                        "HTTP: a script calls both upstreams",
                        both_upstreams(&client),
                    )
                    .await;
            }
            Err(e) => report.check("HTTP: connect", async { Err(e) }).await,
        },
        Err(e) => report.check("HTTP: start", async { Err(e) }).await,
    }
    report
        .check("HTTP stateful: a script calls both upstreams", async {
            let server = pctx.http(&config, &["--stateful-http"]).await?;
            both_upstreams(&server.connect().await?).await
        })
        .await;

    // MCP over stdio in sidecar mode: upstream tools are listed and called directly.
    report
        .check("stdio sidecar: upstream tools are called directly", async {
            let servers = json!([
                {"name": "ledger", "url": url},
                {"name": "tally", "command": harness, "args": ["stdio-upstream"]},
            ]);
            let sidecar = pctx::write_config(&pctx.dir, "sidecar.json", "sidecar", &servers)?;
            let client = pctx.stdio(&sidecar).await?;
            let tools = tool_names(&client).await?;
            ensure!(
                tools.contains("execute_typescript"),
                "no execute_typescript in {tools:?}"
            );
            let adds: Vec<_> = tools.iter().filter(|t| t.ends_with("add")).collect();
            ensure!(
                adds.len() == 2,
                "expected an add tool per upstream in {tools:?}"
            );
            for tool in adds {
                let out = pctx::text(&pctx::call(&client, tool, json!({"a": 20, "b": 22})).await?);
                ensure!(out == "42", "{tool} returned {out:?}");
            }
            both_upstreams_with(&client, BOTH_UPSTREAMS_SIDECAR).await?;
            client.cancel().await?;
            Ok(())
        })
        .await;

    report
        .check("remove deletes an upstream", async {
            pctx.cli(&["code-mode", "remove", "tally", "--config", config_arg])
                .await?;
            let saved: Value = serde_json::from_str(&std::fs::read_to_string(&config)?)?;
            let names: Vec<_> = saved["servers"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| s["name"].as_str())
                .collect();
            ensure!(names == ["ledger"], "servers left: {names:?}");
            Ok(())
        })
        .await;

    report.finish()
}

async fn tool_names(client: &Client) -> anyhow::Result<BTreeSet<String>> {
    let tools = tokio::time::timeout(pctx::TIMEOUT, client.list_all_tools())
        .await
        .context("tools/list timed out")??;
    Ok(tools.into_iter().map(|t| t.name.to_string()).collect())
}

async fn catalog_tools(client: &Client) -> anyhow::Result<()> {
    let tools = tool_names(client).await?;
    let expected: BTreeSet<String> = [
        "execute_typescript",
        "get_function_details",
        "list_functions",
    ]
    .map(String::from)
    .into();
    ensure!(tools == expected, "tools: {tools:?}");
    Ok(())
}

async fn both_upstreams(client: &Client) -> anyhow::Result<()> {
    both_upstreams_with(client, BOTH_UPSTREAMS).await
}

async fn both_upstreams_with(client: &Client, script: &str) -> anyhow::Result<()> {
    let out = pctx::execute(client, script).await?;
    ensure!(
        out.contains("Code Executed Successfully: true") && out.contains("3+7"),
        "unexpected result:\n{out}"
    );
    Ok(())
}
