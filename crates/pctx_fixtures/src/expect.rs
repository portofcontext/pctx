use serde::Deserialize;
use serde_json::Value;

use crate::observed::Observed;

/// What a fixture's result must be. Every field but `success` is checked only when given.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expect {
    pub success: bool,
    /// The value `run()` returned; `null` when it returned nothing or didn't finish.
    pub output: Option<Value>,
    pub stdout: Option<String>,
    pub stderr: Option<String>,
    /// The type errors, in order. `[]` means the script must type check.
    pub diagnostics: Option<Vec<ExpectedDiagnostic>>,
    /// Text that must appear in stdout, stderr or the output.
    #[serde(default)]
    pub contains: Vec<String>,
    /// Text that must not appear in stdout, stderr or the output.
    #[serde(default)]
    pub excludes: Vec<String>,
    /// The longest the run may take, for scripts that must finish without waiting for the
    /// 120 s timeout.
    pub max_ms: Option<u64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExpectedDiagnostic {
    pub code: Codes,
    pub line: Option<u32>,
    pub column: Option<u32>,
}

/// One TypeScript error code, or a list of codes any of which is accepted (the checker may
/// report a different but equivalent one between TypeScript versions).
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum Codes {
    One(u32),
    Any(Vec<u32>),
}

impl Codes {
    fn matches(&self, code: u32) -> bool {
        match self {
            Codes::One(c) => *c == code,
            Codes::Any(cs) => cs.contains(&code),
        }
    }
}

const PREFIX: &str = "// @expect ";

impl Expect {
    /// Parses the `// @expect <json>` first line of a fixture.
    ///
    /// # Errors
    ///
    /// Returns an error if the first line isn't an `@expect` comment or its JSON is invalid.
    pub fn parse(source: &str) -> Result<Self, String> {
        let line = source.lines().next().unwrap_or_default();
        let json = line
            .strip_prefix(PREFIX)
            .ok_or_else(|| format!("the first line must start with {PREFIX:?}"))?;
        serde_json::from_str(json).map_err(|e| format!("invalid @expect: {e}"))
    }

    /// Every way `observed` differs from this expectation.
    pub(crate) fn problems(&self, observed: &Observed) -> Vec<String> {
        let mut problems = Vec::new();
        if observed.success != self.success {
            problems.push(format!(
                "success: expected {}, got {}",
                self.success, observed.success
            ));
        }
        if let Some(output) = &self.output
            && *output != observed.output
        {
            problems.push(format!(
                "output: expected {output}, got {}",
                observed.output
            ));
        }
        if let Some(stdout) = &self.stdout
            && *stdout != observed.stdout
        {
            problems.push(format!(
                "stdout: expected {stdout:?}, got {:?}",
                observed.stdout
            ));
        }
        if let Some(stderr) = &self.stderr
            && *stderr != observed.stderr
        {
            problems.push(format!(
                "stderr: expected {stderr:?}, got {:?}",
                observed.stderr
            ));
        }
        if let Some(expected) = &self.diagnostics {
            problems.extend(diagnostic_problems(expected, &observed.diagnostics()));
        }
        let all = format!(
            "{}\n{}\n{}",
            observed.stdout, observed.stderr, observed.output
        );
        for text in &self.contains {
            if !all.contains(text.as_str()) {
                problems.push(format!("missing {text:?}"));
            }
        }
        if let Some(max) = self.max_ms
            && observed.elapsed_ms > max
        {
            problems.push(format!(
                "took {} ms, expected at most {max} ms",
                observed.elapsed_ms
            ));
        }
        for text in &self.excludes {
            if all.contains(text.as_str()) {
                problems.push(format!("unexpected {text:?}"));
            }
        }
        problems
    }
}

fn diagnostic_problems(
    expected: &[ExpectedDiagnostic],
    actual: &[crate::observed::Diagnostic],
) -> Vec<String> {
    if expected.len() != actual.len() {
        return vec![format!(
            "diagnostics: expected {}, got {}: {actual:?}",
            expected.len(),
            actual.len()
        )];
    }
    expected
        .iter()
        .zip(actual)
        .enumerate()
        .filter(|(_, (e, a))| {
            !e.code.matches(a.code)
                || e.line.is_some_and(|l| Some(l) != a.line)
                || e.column.is_some_and(|c| Some(c) != a.column)
        })
        .map(|(i, (e, a))| format!("diagnostic {i}: expected {e:?}, got {a:?}"))
        .collect()
}
