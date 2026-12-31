//! Type checking for pctx scripts.
//!
//! Uses the TypeScript native checker (`microsoft/TypeScript` `tsc/` Go module), built as a
//! static C archive by `build.rs` and called through [`ffi`]. Scripts are checked in memory
//! against the ES2020 lib and the runtime globals in `globals.d.ts`, with strict options.
//!
//! ```rust,no_run
//! let diagnostics = pctx_checker::check("const x: number = 'a';", &[]).unwrap();
//! assert_eq!(diagnostics[0].code, Some(2322));
//! ```

mod ffi;
pub mod ignored_codes;

use serde::{Deserialize, Serialize};

pub use ffi::SourceFile;
pub use ignored_codes::IGNORED_DIAGNOSTIC_CODES;

/// Ambient declarations for the globals the pctx runtime provides.
pub const GLOBALS_D_TS: &str = include_str!("globals.d.ts");

const GLOBALS_FILE: &str = "/globals.d.ts";
const SCRIPT_FILE: &str = "/script.ts";

/// A single type checking diagnostic.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Diagnostic {
    /// Human-readable error message
    pub message: String,
    /// Line in the script (1-indexed)
    pub line: Option<usize>,
    /// Column in the script (1-indexed)
    pub column: Option<usize>,
    /// Severity level: "error" or "warning"
    pub severity: String,
    /// TypeScript diagnostic code (e.g., 2322 for type mismatch)
    pub code: Option<u32>,
}

#[derive(Debug, thiserror::Error)]
pub enum CheckError {
    /// The checker itself failed (bad request, recovered panic).
    #[error("Internal type check error: {0}")]
    Internal(String),
}

/// Type check `code` as an ES module.
///
/// `extra_files` are checked as additional root files next to the script, e.g. the SDK
/// declarations generated for a session. Their names must be absolute (`/sdk.d.ts`) and must
/// not be `/globals.d.ts` or `/script.ts`. Positions in the script are unaffected by them.
///
/// Returns only relevant diagnostics (see [`is_relevant_error`]) located in the script, in
/// source order. An empty vec means the script may run.
///
/// # Errors
///
/// Returns [`CheckError::Internal`] if the checker fails; type errors are diagnostics, not
/// errors.
pub fn check(code: &str, extra_files: &[SourceFile]) -> Result<Vec<Diagnostic>, CheckError> {
    let mut files = Vec::with_capacity(extra_files.len() + 2);
    files.push(SourceFile {
        name: GLOBALS_FILE.into(),
        content: GLOBALS_D_TS.into(),
    });
    files.extend_from_slice(extra_files);
    files.push(SourceFile {
        name: SCRIPT_FILE.into(),
        content: code.into(),
    });

    let response = ffi::check(&ffi::CheckRequest {
        files,
        compiler_options: serde_json::json!({
            "target": "es2020",
            "module": "es2020",
            "strict": true,
            "lib": ["es2020"],
            "noEmit": true,
        }),
    })?;
    if let Some(error) = response.error {
        return Err(CheckError::Internal(error));
    }

    let mut diagnostics: Vec<Diagnostic> = response
        .diagnostics
        .unwrap_or_default()
        .into_iter()
        .filter(|d| d.file.as_deref() == Some(SCRIPT_FILE))
        .map(|d| Diagnostic {
            message: d.message,
            line: d.line.map(|l| l as usize),
            column: d.column.map(|c| c as usize),
            severity: if d.category == "error" {
                "error"
            } else {
                "warning"
            }
            .into(),
            code: Some(d.code),
        })
        .filter(is_relevant_error)
        .collect();
    diagnostics.sort_by_key(|d| (d.line, d.column));
    Ok(diagnostics)
}

/// Whether a diagnostic indicates a real problem rather than TypeScript-only strictness.
///
/// Diagnostics without a code are always relevant; otherwise the code must not be in
/// [`IGNORED_DIAGNOSTIC_CODES`].
pub fn is_relevant_error(diagnostic: &Diagnostic) -> bool {
    diagnostic
        .code
        .is_none_or(|code| !IGNORED_DIAGNOSTIC_CODES.contains(&code))
}

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
