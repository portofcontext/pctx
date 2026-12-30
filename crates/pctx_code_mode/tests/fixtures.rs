//! Every script in `crates/pctx_fixtures/scripts`, run in process through `CodeMode::execute_typescript`
//! with the ledger tools registered as callbacks. `pctx-integration scripts` runs the same files
//! through the built binary.

#![allow(
    clippy::needless_pass_by_value,
    reason = "datatest-stable passes the file as a String"
)]

use std::{path::Path, sync::Arc};

use pctx_code_mode::{CodeMode, config::ToolDisclosure, model::CallbackConfig, registry};
use pctx_fixtures::{Observed, ledger};

fn run_fixture(_path: &Path, source: String) -> datatest_stable::Result<()> {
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
            .execute_typescript(&source, ToolDisclosure::Catalog, Some(registry))
            .await?;
        let observed = Observed {
            success: result.success,
            output: result.output.unwrap_or_default(),
            stdout: result.stdout,
            stderr: result.stderr,
            elapsed_ms: started.elapsed().as_millis() as u64,
        };
        pctx_fixtures::check(&source, &observed)?;
        Ok(())
    })
}

datatest_stable::harness! {
    { test = run_fixture, root = "../pctx_fixtures/scripts", pattern = pctx_fixtures::PATTERN },
}
