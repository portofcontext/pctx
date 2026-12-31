use crate::{ExecuteOptions, execute};
use pctx_registry::PctxRegistry;
use serde_json::json;
use std::time::Duration;

fn one_second() -> ExecuteOptions {
    ExecuteOptions::new().with_timeout(Duration::from_secs(1))
}

#[tokio::test]
async fn a_busy_loop_is_stopped_and_the_next_run_works() {
    let result = execute("while (true) {}", one_second())
        .await
        .expect("executor should report the stop as a failed run");
    assert!(!result.success);
    // The loop iteration limit usually trips first; in slow (debug) builds the timeout can.
    assert!(
        result.stderr.contains("loop iteration limit") || result.stderr.contains("exceeded 1s"),
        "stderr: {}",
        result.stderr
    );

    let next = execute("export default 1 + 1;", ExecuteOptions::new())
        .await
        .expect("the next run should not wait on the stopped one");
    assert_eq!(next.output, Some(json!(2)));
}

#[tokio::test]
async fn a_run_waiting_forever_is_stopped() {
    let code = r"
async function test() {
    await new Promise((r) => setTimeout(r, 600_000));
}
export default await test();
";
    let result = execute(code, one_second())
        .await
        .expect("executor should report the timeout as a failed run");
    assert!(!result.success);
    assert!(
        result.stderr.contains("exceeded 1s"),
        "stderr: {}",
        result.stderr
    );
}

/// Boa reports the loop limit differently before and after a module's first `await`; both
/// must read as a loop limit error.
#[tokio::test]
async fn the_loop_limit_is_reported_before_and_after_await() {
    for code in [
        "while (true) {}\nexport default await Promise.resolve(1);",
        "async function f() {\n    await 1;\n    while (true) {}\n}\nexport default await f();",
    ] {
        let result = execute(code, ExecuteOptions::new())
            .await
            .expect("executor should report the stop as a failed run");
        assert!(!result.success, "{code}");
        assert!(
            result.stderr.contains("loop iteration limit"),
            "{code}: {}",
            result.stderr
        );
    }
}

/// Timers that are always due (a `setTimeout(f, 0)` chain, an interval slower than its period)
/// must not keep the executor from reaching its own timeout. Calls the runtime directly: through
/// `execute`, the caller's timeout would report the run as stopped while its thread kept going.
#[tokio::test]
async fn endless_due_timers_are_stopped() {
    for code in [
        "function f() { setTimeout(f, 0); }\nf();\nexport default 1;",
        "setInterval(() => { const end = Date.now() + 5; while (Date.now() < end) {} }, 1);\nexport default 1;",
    ] {
        let (tx, rx) = tokio::sync::oneshot::channel();
        let host = tokio::runtime::Handle::current();
        std::thread::spawn(move || {
            let output =
                crate::runtime::run(code, PctxRegistry::default(), Duration::from_secs(1), host);
            let _ = tx.send(output.error.map(|e| e.message));
        });
        let error = tokio::time::timeout(Duration::from_secs(10), rx)
            .await
            .unwrap_or_else(|_| panic!("the runtime should stop on its own: {code}"))
            .expect("the run thread should send a result");
        assert!(
            error.as_deref().is_some_and(|e| e.contains("exceeded 1s")),
            "{code}\nerror: {error:?}"
        );
    }
}
