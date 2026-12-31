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
//!
//! [`disclosures`] gives the tool disclosures a fixture runs under, from its file name. A fixture
//! that calls tools is written once per disclosure, as a pair side by side:
//! `NN_name.catalog.ts` calls `Ledger.add(...)` and `NN_name.sidecar.ts` calls
//! `invoke({ name: "ledger__add", ... })`. A fixture with no suffix calls no tool and runs under
//! both.

mod expect;
pub mod ledger;
mod observed;

use std::path::{Path, PathBuf};

pub use expect::{Codes, Expect, ExpectedDiagnostic};
pub use observed::{Diagnostic, Observed};

/// Fixtures under the scripts directory, as a `datatest-stable` pattern.
pub const PATTERN: &str = r"\.ts$";

/// A tool disclosure a fixture runs under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disclosure {
    Catalog,
    Sidecar,
}

impl Disclosure {
    /// The name `pctx.json`'s `disclosure` takes.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Catalog => "catalog",
            Self::Sidecar => "sidecar",
        }
    }
}

impl std::fmt::Display for Disclosure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The disclosures the fixture at `path` runs under: only catalog for `*.catalog.ts`, only
/// sidecar for `*.sidecar.ts`, both for any other `.ts`.
#[must_use]
pub fn disclosures(path: &Path) -> &'static [Disclosure] {
    match only_disclosure(path) {
        Some(Disclosure::Catalog) => &[Disclosure::Catalog],
        Some(Disclosure::Sidecar) => &[Disclosure::Sidecar],
        None => &[Disclosure::Catalog, Disclosure::Sidecar],
    }
}

/// The one disclosure a fixture is written for, from its `.catalog.ts` or `.sidecar.ts` suffix.
fn only_disclosure(path: &Path) -> Option<Disclosure> {
    let stem = Path::new(path.file_stem()?);
    match stem.extension()?.to_str()? {
        "catalog" => Some(Disclosure::Catalog),
        "sidecar" => Some(Disclosure::Sidecar),
        _ => None,
    }
}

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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Disclosure, disclosures, only_disclosure, scripts};

    #[test]
    fn disclosures_come_from_the_suffix() {
        let catalog = Path::new("run/04_parallel_tools.catalog.ts");
        let sidecar = Path::new("run/04_parallel_tools.sidecar.ts");
        let both = Path::new("run/01_return_number.ts");
        assert_eq!(disclosures(catalog), [Disclosure::Catalog]);
        assert_eq!(disclosures(sidecar), [Disclosure::Sidecar]);
        assert_eq!(
            disclosures(both),
            [Disclosure::Catalog, Disclosure::Sidecar]
        );
    }

    /// A fixture that calls tools has a version for every disclosure, so each `.catalog.ts` has a
    /// `.sidecar.ts` beside it and each `.sidecar.ts` a `.catalog.ts`.
    #[test]
    fn every_disclosure_specific_fixture_has_its_pair() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts");
        let found = scripts(&dir).expect("can't read the scripts directory");
        let missing: Vec<String> = found
            .iter()
            .filter_map(|path| {
                let pair = match only_disclosure(path)? {
                    Disclosure::Catalog => "sidecar",
                    Disclosure::Sidecar => "catalog",
                };
                let base = path.file_stem()?.to_str()?.rsplit_once('.')?.0;
                let pair = path.with_file_name(format!("{base}.{pair}.ts"));
                (!found.contains(&pair))
                    .then(|| format!("{} has no {}", rel(&dir, path), rel(&dir, &pair)))
            })
            .collect();
        assert!(missing.is_empty(), "{}", missing.join("\n"));
    }

    fn rel(dir: &Path, path: &Path) -> String {
        path.strip_prefix(dir).unwrap_or(path).display().to_string()
    }
}
