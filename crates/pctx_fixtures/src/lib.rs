//! The script fixtures in `crates/pctx_fixtures/scripts`, shared by two test suites so both check the same
//! scripts against the same expectations:
//!
//! - `pctx_code_mode/tests/fixtures.rs` runs each one in process, with the [`ledger`] tools
//!   registered as callbacks;
//! - `pctx-integration scripts` runs each one through a built `pctx` binary, with the
//!   [`ledger`] tools served by an upstream MCP server.
//!
//! A fixture is a complete script (an `async function run()`), sent as is. Its first line is
//! `// @expect <json>`, parsed by [`Expect::parse`]. Line numbers in diagnostics are lines of
//! the fixture file, comment included.

mod expect;
pub mod ledger;
mod observed;

use std::path::{Path, PathBuf};

pub use expect::{Codes, Expect, ExpectedDiagnostic};
pub use observed::{Diagnostic, Observed};

/// Fixtures under the scripts directory, as a `datatest-stable` pattern.
pub const PATTERN: &str = r"\.ts$";

/// Every fixture under `dir`, sorted by path.
///
/// # Errors
///
/// Returns an error if `dir` or one of its subdirectories can't be read.
pub fn scripts(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir)? {
            let path = entry?.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "ts") {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Checks one fixture's result against its `@expect` line.
///
/// # Errors
///
/// Returns every mismatch, one per line, followed by the result.
pub fn check(source: &str, observed: &Observed) -> Result<(), String> {
    let expect = Expect::parse(source)?;
    let problems = expect.problems(observed);
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!("{}\n{observed}", problems.join("\n")))
    }
}
