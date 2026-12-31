//! Starts the `pctx` binary under test with an empty environment, so nothing from this machine
//! (`PATH`, Go, Node) reaches it, and talks to it the way users do: the CLI, MCP over stdio, MCP
//! over HTTP.

use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use anyhow::{Context, bail, ensure};
use rmcp::{
    RoleClient, ServiceExt,
    model::{CallToolRequestParams, CallToolResult},
    service::RunningService,
    transport::{StreamableHttpClientTransport, TokioChildProcess},
};
use serde_json::{Value, json};
use tokio::process::{Child, Command};

/// How long one command or request may take. Generous: the first script also starts the checker.
pub(crate) const TIMEOUT: Duration = Duration::from_secs(60);

pub(crate) type Client = RunningService<RoleClient, ()>;

pub(crate) struct Pctx {
    bin: PathBuf,
    /// A scratch directory for configs and logs, removed on drop.
    pub(crate) dir: PathBuf,
}

impl Pctx {
    pub(crate) fn new(bin: &str) -> anyhow::Result<Self> {
        let bin = std::fs::canonicalize(bin).with_context(|| format!("no pctx binary at {bin}"))?;
        let dir = std::env::temp_dir().join(format!("pctx-integration-{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        println!("testing {}", bin.display());
        Ok(Self { bin, dir })
    }

    /// `pctx <args>` with an empty environment, run in the scratch directory.
    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.bin);
        command
            .args(args)
            .current_dir(&self.dir)
            .env_clear()
            .stdin(Stdio::null())
            .kill_on_drop(true);
        // Windows needs SYSTEMROOT for sockets and random numbers.
        if let Some(root) = std::env::var_os("SYSTEMROOT") {
            command.env("SYSTEMROOT", root);
        }
        command
    }

    /// Runs a CLI command to completion and returns its output; fails if it exits non-zero.
    pub(crate) async fn cli(&self, args: &[&str]) -> anyhow::Result<String> {
        let output = tokio::time::timeout(TIMEOUT, self.command(args).output())
            .await
            .with_context(|| format!("pctx {} timed out", args.join(" ")))??;
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        ensure!(
            output.status.success(),
            "pctx {} exited with {}:\n{text}",
            args.join(" "),
            output.status
        );
        Ok(text)
    }

    /// `pctx code-mode start --stdio --config <config>`, connected as an MCP client.
    pub(crate) async fn stdio(&self, config: &Path) -> anyhow::Result<Client> {
        let mut command = self.command(&["code-mode", "start", "--stdio", "--quiet", "--config"]);
        command.arg(config).stderr(Stdio::inherit());
        let transport = TokioChildProcess::new(command)?;
        Ok(tokio::time::timeout(TIMEOUT, ().serve(transport))
            .await
            .context("no answer to initialize")??)
    }

    /// `pctx code-mode start --port <free port> --config <config> <extra>`, once it accepts
    /// connections. Its log is kept in the scratch directory and shown if it doesn't start.
    pub(crate) async fn http(&self, config: &Path, extra: &[&str]) -> anyhow::Result<HttpServer> {
        let port = free_port()?;
        let log = self.dir.join(format!("pctx-{port}.log"));
        let mut command = self.command(&["code-mode", "start", "--no-banner", "--port"]);
        command
            .arg(port.to_string())
            .arg("--config")
            .arg(config)
            .args(extra)
            .stdout(std::fs::File::create(&log)?)
            .stderr(std::fs::File::create(&log)?);
        let mut child = command.spawn()?;
        let start = std::time::Instant::now();
        while tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .is_err()
        {
            let log = || std::fs::read_to_string(&log).unwrap_or_default();
            if let Some(status) = child.try_wait()? {
                bail!("pctx exited with {status} before listening:\n{}", log());
            }
            if start.elapsed() > TIMEOUT {
                bail!(
                    "pctx didn't listen on {port} within {TIMEOUT:?}:\n{}",
                    log()
                );
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Ok(HttpServer {
            _child: child,
            url: format!("http://127.0.0.1:{port}/mcp"),
        })
    }
}

impl Drop for Pctx {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub(crate) struct HttpServer {
    _child: Child,
    url: String,
}

impl HttpServer {
    pub(crate) async fn connect(&self) -> anyhow::Result<Client> {
        let transport = StreamableHttpClientTransport::from_uri(self.url.as_str());
        Ok(tokio::time::timeout(TIMEOUT, ().serve(transport))
            .await
            .context("no answer to initialize")??)
    }
}

fn free_port() -> anyhow::Result<u16> {
    Ok(std::net::TcpListener::bind("127.0.0.1:0")?
        .local_addr()?
        .port())
}

/// Writes a config with the given servers and disclosure mode and returns its path.
pub(crate) fn write_config(
    dir: &Path,
    file: &str,
    disclosure: &str,
    servers: &Value,
) -> anyhow::Result<PathBuf> {
    let path = dir.join(file);
    let config = json!({"name": "integration", "version": "0.1.0", "disclosure": disclosure, "servers": servers});
    std::fs::write(&path, config.to_string())?;
    Ok(path)
}

/// Calls a tool and returns the result, failing on a protocol error or a timeout.
pub(crate) async fn call(
    client: &Client,
    tool: &str,
    arguments: Value,
) -> anyhow::Result<CallToolResult> {
    let mut params = CallToolRequestParams::new(tool.to_string());
    if let Value::Object(arguments) = arguments {
        params = params.with_arguments(arguments);
    }
    tokio::time::timeout(TIMEOUT, client.call_tool(params))
        .await
        .with_context(|| format!("no answer from {tool} within {TIMEOUT:?}"))?
        .with_context(|| format!("{tool} failed"))
}

/// The text content of a tool result, joined by newlines.
pub(crate) fn text(result: &CallToolResult) -> String {
    result
        .content
        .iter()
        .filter_map(|c| c.as_text().map(|t| t.text.as_str()))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Runs `code` with `execute_typescript` and returns the result's text.
pub(crate) async fn execute(client: &Client, code: &str) -> anyhow::Result<String> {
    Ok(text(
        &call(client, "execute_typescript", json!({ "code": code })).await?,
    ))
}
