//! The `ledger` tools the fixtures call as `Ledger.<name>` (catalog) or
//! `invoke({ name: "ledger__<name>", ... })` (sidecar). In process they are registered as
//! callbacks with namespace `ledger`; against the binary they are an upstream MCP server named
//! `ledger`. Both register the same names and input schemas and run [`call`], so the generated
//! SDK and the results are the same.

use std::time::Duration;

use serde_json::{Value, json};

/// The namespace (callbacks) and server name (MCP) the tools are registered under.
pub const NAMESPACE: &str = "ledger";

/// The message `fail` rejects with.
pub const FAIL_MESSAGE: &str = "ledger is closed";

pub struct Tool {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "add",
            description: "Adds two numbers",
            input_schema: json!({
                "type": "object",
                "properties": {"a": {"type": "number"}, "b": {"type": "number"}},
                "required": ["a", "b"],
            }),
        },
        Tool {
            name: "echo",
            description: "Returns `text` after `delay_ms` milliseconds (default 0)",
            input_schema: json!({
                "type": "object",
                "properties": {"text": {"type": "string"}, "delay_ms": {"type": "number"}},
                "required": ["text"],
            }),
        },
        Tool {
            name: "fail",
            description: "Always fails",
            input_schema: json!({"type": "object", "properties": {}}),
        },
    ]
}

/// Runs a tool. `Err` is the tool error's message.
///
/// # Errors
///
/// `fail` always returns [`FAIL_MESSAGE`]; an unknown tool returns an error naming it.
pub async fn call(name: &str, args: &Value) -> Result<Value, String> {
    let number = |key: &str| args.get(key).and_then(Value::as_f64).unwrap_or_default();
    match name {
        "add" => {
            // Whole sums as integers, so a result's text is "42", not "42.0".
            let sum = number("a") + number("b");
            Ok(if sum.fract() == 0.0 && sum.abs() < 9e15 {
                json!(sum as i64)
            } else {
                json!(sum)
            })
        }
        "echo" => {
            let ms = number("delay_ms");
            if ms > 0.0 {
                tokio::time::sleep(Duration::from_millis(ms as u64)).await;
            }
            Ok(json!({"text": args.get("text").cloned().unwrap_or_default()}))
        }
        "fail" => Err(FAIL_MESSAGE.to_string()),
        _ => Err(format!("no ledger tool {name:?}")),
    }
}
