//! Runtime behavior a script's result can't show: when tool calls start and end, concurrent
//! executions, and the recursion limit's message at the top level. The rest of the runtime's
//! behavior (timers, microtasks, tool errors, Temporal) is fixtures in
//! `crates/pctx_fixtures/scripts/run`.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use pctx_registry::PctxRegistry;
use serde_json::{Value, json};

use crate::{ExecuteOptions, ExecuteResult, execute};

type CallLog = Arc<Mutex<Vec<String>>>;

/// Registry with a delayed tool and an immediate tool.
/// Every call start/end is recorded in `log`.
fn registry(log: &CallLog) -> PctxRegistry {
    let registry = PctxRegistry::default();

    let l = log.clone();
    registry
        .add_callback(
            "probe.slow",
            Arc::new(move |args: Option<Value>| {
                let l = l.clone();
                Box::pin(async move {
                    let args = args.unwrap_or_default();
                    let tag = args["tag"].as_str().unwrap_or("?").to_string();
                    let ms = args["ms"].as_u64().unwrap_or(0);
                    l.lock().unwrap().push(format!("start:{tag}"));
                    tokio::time::sleep(Duration::from_millis(ms)).await;
                    l.lock().unwrap().push(format!("end:{tag}"));
                    Ok(json!({ "tag": tag }))
                })
            }),
        )
        .expect("callback registration should succeed");

    let l = log.clone();
    registry
        .add_callback(
            "probe.sync",
            Arc::new(move |args: Option<Value>| {
                let l = l.clone();
                Box::pin(async move {
                    let tag = args.unwrap_or_default()["tag"]
                        .as_str()
                        .unwrap_or("?")
                        .to_string();
                    l.lock().unwrap().push(format!("sync:{tag}"));
                    Ok(json!(tag))
                })
            }),
        )
        .expect("callback registration should succeed");

    registry
}

async fn run(code: &str, log: &CallLog) -> ExecuteResult {
    tokio::time::timeout(
        Duration::from_secs(30),
        execute(code, ExecuteOptions::new().with_registry(registry(log))),
    )
    .await
    .expect("execution should not hang")
    .expect("execution should not error internally")
}

fn assert_ok(result: &ExecuteResult) {
    assert!(
        result.success,
        "execution failed: runtime_error={:?} diagnostics={:?}",
        result.runtime_error, result.diagnostics
    );
}

#[tokio::test]
async fn test_parallel_tool_calls_run_concurrently() {
    let log = CallLog::default();
    let result = run(
        r#"
async function test() {
    const t0 = Date.now();
    const results = await Promise.all([
        invokeInternal({ name: "probe.slow", arguments: { tag: "a", ms: 300 } }),
        invokeInternal({ name: "probe.slow", arguments: { tag: "b", ms: 100 } }),
        invokeInternal({ name: "probe.slow", arguments: { tag: "c", ms: 200 } }),
    ]);
    return { results, elapsed: Date.now() - t0 };
}
export default await test();
"#,
        &log,
    )
    .await;

    assert_ok(&result);
    let output = result.output.expect("should have output");
    assert_eq!(
        output["results"],
        json!([{ "tag": "a" }, { "tag": "b" }, { "tag": "c" }]),
        "Promise.all should keep input order"
    );
    let elapsed = output["elapsed"].as_u64().unwrap();
    assert!(
        elapsed < 550,
        "tool calls should overlap (took {elapsed}ms, sequential would be ~600ms)"
    );

    let calls = log.lock().unwrap().clone();
    assert_eq!(
        calls,
        vec!["start:a", "start:b", "start:c", "end:b", "end:c", "end:a"],
        "all calls should start before any finishes"
    );
}

#[tokio::test]
async fn test_sequential_tool_calls_do_not_overlap() {
    let log = CallLog::default();
    let result = run(
        r#"
async function test() {
    const out: unknown[] = [];
    for (const tag of ["x", "y", "z"]) {
        out.push(await invokeInternal({ name: "probe.slow", arguments: { tag, ms: 20 } }));
    }
    return out;
}
export default await test();
"#,
        &log,
    )
    .await;

    assert_ok(&result);
    assert_eq!(
        result.output,
        Some(json!([{ "tag": "x" }, { "tag": "y" }, { "tag": "z" }]))
    );
    assert_eq!(
        log.lock().unwrap().clone(),
        vec!["start:x", "end:x", "start:y", "end:y", "start:z", "end:z"]
    );
}

/// Boa's recursion limit stops the run; unlike a `RangeError` it can't be caught.
#[tokio::test]
async fn test_unbounded_recursion_is_stopped() {
    let log = CallLog::default();
    let result = run(
        r"
function recurse(n: number): number { return recurse(n + 1) + 1; }
let msg = '';
try { recurse(0); } catch (e) { msg = 'caught'; }
export default msg;
",
        &log,
    )
    .await;

    assert!(!result.success);
    let error = result.runtime_error.expect("should have runtime error");
    assert_eq!(
        error.message,
        "Execution exceeded the recursion limit and was stopped"
    );
}

/// Like `concurrent_execute`, but each execution also exercises async ops
/// (tool calls, timers).
#[test]
fn test_concurrent_executions_with_async_ops() {
    let handles: Vec<_> = (0..4)
        .map(|i| {
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap();
                rt.block_on(async {
                    for j in 0..3 {
                        let log = CallLog::default();
                        let code = format!(
                            r#"
async function test() {{
    await new Promise((r) => setTimeout(r, 5));
    const [a, b] = await Promise.all([
        invokeInternal({{ name: "probe.slow", arguments: {{ tag: "{i}-{j}", ms: 10 }} }}),
        invokeInternal({{ name: "probe.sync", arguments: {{ tag: "{i}-{j}" }} }}),
    ]);
    return {{ sum: {i} + {j}, a, b }};
}}
export default await test();
"#
                        );
                        let result = run(&code, &log).await;
                        assert_ok(&result);
                        assert_eq!(
                            result.output,
                            Some(json!({
                                "sum": i + j,
                                "a": { "tag": format!("{i}-{j}") },
                                "b": format!("{i}-{j}"),
                            })),
                            "iteration {i}_{j}"
                        );
                    }
                });
            })
        })
        .collect();

    for h in handles {
        h.join().unwrap();
    }
}
