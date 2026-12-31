use crate::{ExecuteOptions, execute};

#[tokio::test]
async fn test_no_default_export() {
    let code = r"
const x = 42;
console.log(x);
";

    let result = execute(code, ExecuteOptions::new())
        .await
        .expect("execution should succeed");
    assert!(result.success, "Code should execute successfully");
    assert!(
        result.output.is_none(),
        "Should have no output when no default export"
    );
    assert!(
        result.stdout.contains("42"),
        "Should still capture console output"
    );
}
