//! Every script in `crates/pctx_fixtures/scripts`, run in process through `CodeMode::execute_typescript`
//! with the ledger tools registered as callbacks, under each disclosure `pctx_fixtures::disclosures`
//! gives it. `pctx-integration scripts` runs the same files through the built binary.

#![allow(
    clippy::needless_pass_by_value,
    reason = "datatest-stable passes the file as a String"
)]

use std::{path::Path, sync::Arc};

use pctx_code_mode::{CodeMode, config::ToolDisclosure, model::CallbackConfig, registry};
use pctx_fixtures::{Disclosure, Observed, ledger};

const SCRIPTS: &str = "../pctx_fixtures/scripts";

fn run_fixture(path: &Path, source: String) -> datatest_stable::Result<()> {
    for &disclosure in pctx_fixtures::disclosures(path) {
        run_under(disclosure, &source).map_err(|e| format!("{disclosure}: {e}"))?;
    }
    Ok(())
}

fn run_under(disclosure: Disclosure, source: &str) -> datatest_stable::Result<()> {
    let disclosure = match disclosure {
        Disclosure::Catalog => ToolDisclosure::Catalog,
        Disclosure::Sidecar => ToolDisclosure::Sidecar,
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let callbacks: Vec<CallbackConfig> = ledger::tools()
            .into_iter()
            .map(|t| CallbackConfig {
                name: t.name.to_string(),
                namespace: Some(ledger::NAMESPACE.to_string()),
                description: Some(t.description.to_string()),
                input_schema: Some(t.input_schema),
                output_schema: None,
            })
            .collect();
        let (code_mode, report) = CodeMode::default().with_callbacks(&callbacks);
        assert!(report.failed.is_empty(), "{report:?}");

        let registry = registry::PctxRegistry::default();
        for callback in &callbacks {
            let name = callback.name.clone();
            registry.add_callback(
                &callback.id(),
                Arc::new(move |args| {
                    let name = name.clone();
                    Box::pin(async move { ledger::call(&name, &args.unwrap_or_default()).await })
                }),
            )?;
        }

        let started = std::time::Instant::now();
        let result = code_mode
            .execute_typescript(source, disclosure, Some(registry))
            .await?;
        let observed = Observed {
            success: result.success,
            output: result.output.unwrap_or_default(),
            stdout: result.stdout,
            stderr: result.stderr,
            elapsed_ms: started.elapsed().as_millis() as u64,
        };
        pctx_fixtures::check(source, &observed)?;
        Ok(())
    })
}

datatest_stable::harness! {
    { test = run_fixture, root = SCRIPTS, pattern = pctx_fixtures::PATTERN },
}
