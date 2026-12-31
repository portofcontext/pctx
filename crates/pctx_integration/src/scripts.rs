//! The script fixtures (`crates/pctx_fixtures/scripts`, checked by `pctx_fixtures`) through
//! `execute_typescript`. `pctx_code_mode/tests/fixtures.rs` runs the same files in process.
//!
//! One `pctx code-mode start --stdio` process per disclosure runs, in turn, every fixture that
//! `pctx_fixtures::disclosures` gives that disclosure, then two scripts that check that globals
//! don't leak from one run to the next.

use std::{
    path::Path,
    time::{Duration, Instant},
};

use anyhow::{Context, bail};
use pctx_fixtures::{Disclosure, Observed, ledger};
use serde_json::json;

use crate::{
    pctx::{self, Pctx},
    report::Report,
    upstream,
};

pub(crate) async fn run(bin: &str, fixtures: &str) -> anyhow::Result<()> {
    let fixtures = Path::new(fixtures);
    let scripts = pctx_fixtures::scripts(fixtures)
        .with_context(|| format!("can't read fixtures in {}", fixtures.display()))?;
    if scripts.is_empty() {
        bail!("no fixtures in {}", fixtures.display());
    }

    let pctx = Pctx::new(bin)?;
    let url = upstream::serve_http().await?;

    let mut report = Report::default();
    for disclosure in [Disclosure::Catalog, Disclosure::Sidecar] {
        let config = pctx::write_config(
            &pctx.dir,
            &format!("{disclosure}.json"),
            disclosure.as_str(),
            &json!([{"name": ledger::NAMESPACE, "url": url}]),
        )?;
        let client = pctx.stdio(&config).await?;

        for script in &scripts {
            if !pctx_fixtures::disclosures(script).contains(&disclosure) {
                continue;
            }
            let name = script.strip_prefix(fixtures).unwrap_or(script);
            let name = name.to_string_lossy().replace('\\', "/");
            report
                .check(&format!("{disclosure}: {name}"), fixture(&client, script))
                .await;
        }
        report
            .check(
                &format!("{disclosure}: globals don't leak between runs"),
                no_leak(&client),
            )
            .await;
        client.cancel().await?;
    }
    report.finish()
}

async fn fixture(client: &pctx::Client, script: &Path) -> anyhow::Result<()> {
    let source = std::fs::read_to_string(script)?;
    let started = Instant::now();
    let text = pctx::execute(client, &source).await?;
    let observed = Observed::from_markdown(&text, started.elapsed()).map_err(anyhow::Error::msg)?;
    pctx_fixtures::check(&source, &observed).map_err(anyhow::Error::msg)
}

async fn no_leak(client: &pctx::Client) -> anyhow::Result<()> {
    let set = "async function run() { (globalThis as any).leaked = 1; return typeof (globalThis as any).leaked; }";
    let get = "async function run() { return typeof (globalThis as any).leaked; }";
    for (code, expected) in [(set, "number"), (get, "undefined")] {
        let text = pctx::execute(client, code).await?;
        let observed =
            Observed::from_markdown(&text, Duration::ZERO).map_err(anyhow::Error::msg)?;
        if !observed.success || observed.output != json!(expected) {
            bail!("expected {expected:?}\n{observed}");
        }
    }
    Ok(())
}
