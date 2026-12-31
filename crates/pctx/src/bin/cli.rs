// One allocator on every target. musl's own allocator is slow under multithreaded load.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use clap::Parser;
use pctx::Cli;

#[tokio::main]
async fn main() {
    // Install default crypto provider for rustls (used by HTTPS connections to upstream MCP servers)
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

    let cli = Cli::parse();

    if let Err(e) = cli.handle().await {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
