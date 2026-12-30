//! Text decoding, base64 and structuredClone. The other globals, console formatting, timers
//! and TypeScript-only syntax are fixtures in `crates/pctx_fixtures/scripts/run`.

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
