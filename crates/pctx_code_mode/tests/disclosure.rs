//! The script `execute_typescript` runs under each `ToolDisclosure`, for two servers that both
//! have a `search_issues` tool with different schemas (#219). Each script is snapshotted and must
//! typecheck.

use pctx_code_mode::{
    CodeMode,
    codegen::{RootSchema, Tool, ToolSet},
};
use serde_json::json;

fn schema(value: serde_json::Value) -> RootSchema {
    serde_json::from_value(value).expect("invalid schema")
}

/// `github` and `linear` servers, each with a `search_issues` tool.
fn same_tool_name_on_two_servers() -> CodeMode {
    let github = ToolSet::new(
        Some("github".into()),
        "GitHub MCP server",
        vec![Tool::new(
            "search_issues",
            Some("Search GitHub issues".into()),
            Some(schema(json!({
                "type": "object",
                "required": ["query"],
                "properties": { "query": { "type": "string" }, "repo": { "type": "string" } }
            }))),
            Some(schema(json!({
                "type": "object",
                "required": ["total"],
                "properties": { "total": { "type": "number" } }
            }))),
        )],
    );
    let linear = ToolSet::new(
        Some("linear".into()),
        "Linear MCP server",
        vec![Tool::new(
            "search_issues",
            Some("Search Linear issues".into()),
            Some(schema(json!({
                "type": "object",
                "required": ["term"],
                "properties": { "term": { "type": "string" }, "team_id": { "type": "string" } }
            }))),
            Some(schema(json!({
                "type": "object",
                "required": ["nodes"],
                "properties": { "nodes": { "type": "array", "items": { "type": "string" } } }
            }))),
        )],
    );

    let mut code_mode = CodeMode::default();
    code_mode.add_tool_set(github).unwrap();
    code_mode.add_tool_set(linear).unwrap();
    code_mode
}

fn assert_typechecks(script: &str) {
    let diagnostics = pctx_checker::check(script, &[]).expect("typecheck did not run");
    assert!(
        diagnostics.is_empty(),
        "script failed typecheck: {diagnostics:#?}\n\n{script}"
    );
}

#[test]
fn catalog_same_tool_name_on_two_servers() {
    let code = r#"async function run() {
  const gh = await Github.searchIssues({ query: "bug" });
  const ln = await Linear.searchIssues({ term: "bug" });
  return { gh: gh.total, ln: ln.nodes.length };
}"#;
    let script = same_tool_name_on_two_servers().catalog_script(code);

    insta::assert_snapshot!(script);
    assert_typechecks(&script);
}

#[test]
fn sidecar_same_tool_name_on_two_servers() {
    let code = r#"async function run() {
  const gh = await invoke({ name: "github__search_issues", arguments: { query: "bug" } });
  const ln = await invoke({ name: "linear__search_issues", arguments: { term: "bug" } });
  return { gh: gh.total, ln: ln.nodes.length };
}"#;
    let script = same_tool_name_on_two_servers().sidecar_script(code);

    insta::assert_snapshot!(script);
    assert_typechecks(&script);
}
