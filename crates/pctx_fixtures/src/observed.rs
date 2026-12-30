use std::{fmt::Display, time::Duration};

use serde_json::Value;

/// A script's result: built from `ExecuteTypescriptOutput` in process, or parsed from the
/// `execute_typescript` text a `pctx` binary returns over MCP.
#[derive(Debug, Clone, PartialEq)]
pub struct Observed {
    pub success: bool,
    pub output: Value,
    pub stdout: String,
    pub stderr: String,
    /// How long the run took, as the caller measured it.
    pub elapsed_ms: u64,
}

/// A type error, parsed from the `Line L, Column C, TSnnnn: message` lines in stderr.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: u32,
    pub line: Option<u32>,
    pub column: Option<u32>,
}

const SUCCESS: &str = "Code Executed Successfully: ";
const RETURN_VALUE: &str = "\n\n# Return Value\n```json\n";
const STDOUT: &str = "\n```\n\n# STDOUT\n";
const STDERR: &str = "\n\n# STDERR\n";

impl Observed {
    /// Parses the text of an `execute_typescript` result (`ExecuteTypescriptOutput::markdown`),
    /// from a run that took `elapsed`.
    ///
    /// # Errors
    ///
    /// Returns an error if the text isn't in that format.
    pub fn from_markdown(text: &str, elapsed: Duration) -> Result<Self, String> {
        let bad = || format!("not an execute_typescript result:\n{text}");
        let rest = text.strip_prefix(SUCCESS).ok_or_else(bad)?;
        let (success, rest) = rest.split_once(RETURN_VALUE).ok_or_else(bad)?;
        let (output, rest) = rest.split_once(STDOUT).ok_or_else(bad)?;
        let (stdout, stderr) = rest.split_once(STDERR).ok_or_else(bad)?;
        Ok(Self {
            success: success.parse().map_err(|_| bad())?,
            output: serde_json::from_str(output).map_err(|_| bad())?,
            stdout: stdout.to_string(),
            stderr: stderr.strip_suffix('\n').unwrap_or(stderr).to_string(),
            elapsed_ms: elapsed.as_millis() as u64,
        })
    }

    /// The type errors reported in stderr, in order.
    pub fn diagnostics(&self) -> Vec<Diagnostic> {
        self.stderr.lines().filter_map(parse_diagnostic).collect()
    }
}

/// `Line L, Column C, TSnnnn: message`, `Line L, TSnnnn: message` or `TSnnnn: message`.
fn parse_diagnostic(line: &str) -> Option<Diagnostic> {
    let (head, _message) = line.split_once(": ")?;
    let mut parts: Vec<&str> = head.split(", ").collect();
    let code = parts.pop()?.strip_prefix("TS")?.parse().ok()?;
    let number = |prefix: &str, part: Option<&&str>| -> Option<Option<u32>> {
        match part {
            None => Some(None),
            Some(p) => Some(Some(p.strip_prefix(prefix)?.parse().ok()?)),
        }
    };
    if parts.len() > 2 {
        return None;
    }
    Some(Diagnostic {
        code,
        line: number("Line ", parts.first())?,
        column: number("Column ", parts.get(1))?,
    })
}

impl Display for Observed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "  success: {}\n  output: {}\n  stdout: {:?}\n  stderr: {:?}\n  elapsed: {} ms",
            self.success, self.output, self.stdout, self.stderr, self.elapsed_ms
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_markdown() {
        let text = "Code Executed Successfully: false\n\n# Return Value\n```json\n{\n  \"a\": 1\n}\n```\n\n# STDOUT\nhi\nthere\n\n# STDERR\nLine 3, Column 9, TS2322: Type 'string' is not assignable to type 'number'.\nTS1005: ';' expected.\n";
        let observed = Observed::from_markdown(text, Duration::from_millis(7)).unwrap();
        assert_eq!(
            observed,
            Observed {
                success: false,
                output: serde_json::json!({"a": 1}),
                stdout: "hi\nthere".into(),
                stderr: "Line 3, Column 9, TS2322: Type 'string' is not assignable to type 'number'.\nTS1005: ';' expected.".into(),
                elapsed_ms: 7,
            }
        );
        assert_eq!(
            observed.diagnostics(),
            [
                Diagnostic {
                    code: 2322,
                    line: Some(3),
                    column: Some(9)
                },
                Diagnostic {
                    code: 1005,
                    line: None,
                    column: None
                },
            ]
        );
    }

    #[test]
    fn ignores_other_stderr_lines() {
        assert_eq!(parse_diagnostic("Error: boom"), None);
        assert_eq!(parse_diagnostic("warn: Line 1, TSx: no"), None);
    }
}
