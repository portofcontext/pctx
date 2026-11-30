//! The globals scripts see, console formatting, timers and TypeScript-only syntax.

use crate::{ExecuteOptions, ExecuteResult, execute};
use serde_json::json;

/// Run `body` as the body of `async function run()`, the way `pctx_code_mode` wraps scripts.
async fn run(body: &str) -> ExecuteResult {
    let code = format!("async function run() {{\n{body}\n}}\n\nexport default await run();");
    execute(&code, ExecuteOptions::new())
        .await
        .expect("execution should not error internally")
}

#[tokio::test]
async fn enum_and_namespace_are_compiled() {
    let code = r"
enum Color {
  Red,
  Green = 5,
  Blue,
}
namespace Geometry {
  export const unit = 2;
  export function area(w: number, h: number): number {
    return w * h * unit;
  }
}
export default { green: Color.Green, blue: Color.Blue, name: Color[Color.Red], area: Geometry.area(3, 4) };
";
    let result = execute(code, ExecuteOptions::new()).await.unwrap();
    assert!(result.success, "{result:?}");
    assert_eq!(
        result.output,
        Some(json!({ "green": 5, "blue": 6, "name": "Red", "area": 24 }))
    );
}

#[tokio::test]
async fn console_output_is_formatted_and_split_by_stream() {
    let result = run(r#"
  console.log("str", 1, true);
  console.log({ a: 1, b: [1, 2] });
  console.log(null, undefined);
  console.info("info");
  console.debug("debug");
  console.warn("warn");
  console.error("error", { e: "😀" });
  console.log("emoji 😀 é 中文");
"#)
    .await;
    assert!(result.success, "{result:?}");
    assert_eq!(
        result.stdout,
        "str 1 true\n{\"a\":1,\"b\":[1,2]}\nnull undefined\ninfo\ndebug\nemoji 😀 é 中文"
    );
    assert_eq!(result.stderr, "warn\nerror {\"e\":\"😀\"}");
}

#[tokio::test]
async fn a_thrown_error_keeps_earlier_stdout() {
    let result = run(r#"
  console.log("before");
  throw new Error("boom");
"#)
    .await;
    assert!(!result.success);
    assert_eq!(result.stdout, "before");
    assert!(
        result.runtime_error.unwrap().message.contains("boom"),
        "{}",
        result.stderr
    );
}

/// Gaps are wide because Windows timers tick about every 15.6 ms.
#[tokio::test]
async fn timers_fire_in_order_and_can_be_cleared() {
    let result = run(r#"
  const order: string[] = [];
  setTimeout(() => order.push("t400"), 400);
  setTimeout(() => order.push("t200"), 200);
  const cancelled = setTimeout(() => order.push("cancelled"), 10);
  clearTimeout(cancelled);
  let ticks = 0;
  const interval = setInterval(() => {
    ticks++;
    order.push(`i${ticks}`);
    if (ticks === 3) clearInterval(interval);
  }, 1);
  await new Promise((resolve) => setTimeout(resolve, 800));
  return order;
"#)
    .await;
    assert!(result.success, "{result:?}");
    assert_eq!(
        result.output,
        Some(json!(["i1", "i2", "i3", "t200", "t400"]))
    );
}

#[tokio::test]
async fn runtime_globals_are_present_and_host_globals_absent() {
    let result = run(r"
  const g = globalThis as any;
  return {
    absent: [typeof g.fetch, typeof g.require, typeof g.Buffer, typeof g.__ops],
    present: [
      typeof g.invokeInternal,
      typeof g.setTimeout,
      typeof g.clearTimeout,
      typeof g.setInterval,
      typeof g.clearInterval,
      typeof g.queueMicrotask,
      typeof g.TextEncoder,
      typeof g.TextDecoder,
      typeof g.process,
    ],
  };
")
    .await;
    assert!(result.success, "{result:?}");
    assert_eq!(
        result.output,
        Some(json!({
            "absent": ["undefined", "undefined", "undefined", "undefined"],
            "present": ["function", "function", "function", "function", "function", "function", "function", "function", "object"],
        }))
    );
}

#[tokio::test]
async fn text_encoding_round_trips_and_process_is_stubbed() {
    let result = run(r#"
  const text = "héllo 😀 中文";
  const bytes = new TextEncoder().encode(text);
  const back = new TextDecoder().decode(bytes);
  return {
    bytes: bytes.length,
    roundtrip: back === text,
    env: typeof process.env,
    platform: process.platform,
  };
"#)
    .await;
    assert!(result.success, "{result:?}");
    assert_eq!(
        result.output,
        Some(json!({ "bytes": 18, "roundtrip": true, "env": "object", "platform": "linux" }))
    );
}

#[tokio::test]
async fn globals_do_not_leak_between_runs() {
    let first = run("  (globalThis as any).leak = 1;\n  return 1;").await;
    assert!(first.success, "{first:?}");
    let second = run("  return typeof (globalThis as any).leak;").await;
    assert_eq!(second.output, Some(json!("undefined")));
}

#[tokio::test]
async fn a_promise_that_never_settles_fails_without_waiting_for_the_timeout() {
    let started = std::time::Instant::now();
    let result = run("  await new Promise(() => {});").await;
    assert!(!result.success);
    assert!(result.stderr.contains("never settles"), "{}", result.stderr);
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
}

#[tokio::test]
async fn text_decoding_is_spec_compliant() {
    let result = run(r#"
  const invalid = new TextDecoder().decode(new Uint8Array([0x68, 0xff, 0x69]));
  const utf16 = new TextDecoder("utf-16le").decode(new Uint8Array([72, 0, 105, 0]));
  let unsupported = "";
  try {
    new TextDecoder("latin2");
  } catch (e) {
    unsupported = (e as Error).name;
  }
  const big = new TextEncoder().encode("a".repeat(4_000).repeat(4_000)).length;
  return { invalid, utf16, unsupported, big };
"#)
    .await;
    assert!(result.success, "{result:?}");
    assert_eq!(
        result.output,
        Some(
            json!({ "invalid": "h\u{FFFD}i", "utf16": "Hi", "unsupported": "RangeError", "big": 16_000_000 })
        )
    );
}

#[tokio::test]
async fn base64_and_structured_clone_are_available() {
    let result = run(r#"
  const encoded = btoa("hello");
  let invalid = "";
  try {
    atob("%%%");
  } catch (e) {
    // Boa throws a string here, not a DOMException.
    invalid = String(e).split(":")[0];
  }
  const original = { when: new Date(0), tags: new Map([["a", 1]]), nested: { n: 1 } };
  const copy = structuredClone(original);
  copy.nested.n = 2;
  return {
    encoded,
    decoded: atob(encoded),
    invalid,
    deep: original.nested.n === 1,
    date: copy.when instanceof Date && copy.when.getTime() === 0,
    map: copy.tags instanceof Map && copy.tags.get("a") === 1,
  };
"#)
    .await;
    assert!(result.success, "{result:?}");
    assert_eq!(
        result.output,
        Some(
            json!({ "encoded": "aGVsbG8=", "decoded": "hello", "invalid": "InvalidCharacterError", "deep": true, "date": true, "map": true })
        )
    );
}
