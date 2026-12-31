//! Integration tests for a built `pctx` binary, meant to run on a clean machine for each release
//! target: no Go, Rust or Node, and `pctx` itself is started with an empty environment. A green
//! run means the binary works on its own.
//!
//! ```text
//! pctx-integration scripts <path-to-pctx> <fixtures-dir>       every script fixture
//! pctx-integration mcp <path-to-pctx>                         the CLI config commands and the MCP server surfaces
//! ```
//!
//! The upstream MCP servers are this binary too: an HTTP server in-process, and a stdio server
//! when started as `pctx-integration stdio-upstream`.

mod mcp;
mod pctx;
mod report;
mod scripts;
mod upstream;

use std::process::ExitCode;

const USAGE: &str = "usage: pctx-integration scripts <path-to-pctx> <fixtures-dir>\n       pctx-integration mcp <path-to-pctx>";

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["stdio-upstream"] => upstream::serve_stdio().await,
        ["scripts", bin, fixtures] => scripts::run(bin, fixtures).await,
        ["mcp", bin] => mcp::run(bin).await,
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}
