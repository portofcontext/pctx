//! Prints one line per check and fails at the end if any check failed.

use std::{fmt::Display, future::Future};

use anyhow::bail;

#[derive(Default)]
pub(crate) struct Report {
    passed: usize,
    failed: Vec<String>,
}

impl Report {
    /// Runs one check and records its result.
    pub(crate) async fn check<E: Display>(
        &mut self,
        name: &str,
        check: impl Future<Output = Result<(), E>>,
    ) {
        match check.await {
            Ok(()) => {
                println!("ok      {name}");
                self.passed += 1;
            }
            Err(e) => {
                println!("FAILED  {name}\n{}", indent(&e.to_string()));
                self.failed.push(name.to_string());
            }
        }
    }

    pub(crate) fn finish(self) -> anyhow::Result<()> {
        println!("\n{} passed, {} failed", self.passed, self.failed.len());
        if !self.failed.is_empty() {
            bail!("failed: {}", self.failed.join("; "));
        }
        Ok(())
    }
}

fn indent(text: &str) -> String {
    text.lines()
        .map(|l| format!("        {l}"))
        .collect::<Vec<_>>()
        .join("\n")
}
