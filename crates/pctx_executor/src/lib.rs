use pctx_registry::PctxRegistry;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use thiserror::Error;

pub use pctx_checker::{Diagnostic, is_relevant_error};

pub mod events;

pub type Result<T> = std::result::Result<T, ExecutorError>;

/// How long a script may run before it is stopped.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Clone)]
pub struct ExecuteOptions {
    pub registry: PctxRegistry,
    pub timeout: Duration,
}

impl Default for ExecuteOptions {
    fn default() -> Self {
        Self {
            registry: PctxRegistry::default(),
            timeout: DEFAULT_TIMEOUT,
        }
    }
}

impl std::fmt::Debug for ExecuteOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExecuteOptions")
            .field("registry", &self.registry.ids())
            .field("timeout", &self.timeout)
            .finish()
    }
}

impl ExecuteOptions {
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the unified local registry
    ///
    /// This registry contains all local tool callbacks, and mcp server actions
    #[must_use]
    pub fn with_registry(mut self, registry: PctxRegistry) -> Self {
        self.registry = registry;
        self
    }

    /// Stop the script after `timeout` (default [`DEFAULT_TIMEOUT`]).
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}

#[derive(Clone, Debug)]
pub struct ExecuteResult {
    pub success: bool,

    /// Type checking diagnostics (if any)
    pub diagnostics: Vec<Diagnostic>,

    /// Runtime error information (if execution failed)
    pub runtime_error: Option<ExecutionError>,

    /// The default export value from the module (if any)
    pub output: Option<serde_json::Value>,

    /// Standard output from execution
    pub stdout: String,

    /// Standard error from execution
    pub stderr: String,

    pub registry: PctxRegistry,

    /// Full trace of this execution flow.
    pub trace: events::ExecutionTrace,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionError {
    pub message: String,
    pub stack: Option<String>,
}

#[derive(Debug, Error)]
pub enum ExecutorError {
    #[error("Internal executor error: {0}")]
    Internal(String),

    #[error(transparent)]
    TypeCheck(#[from] pctx_checker::CheckError),
}

/// Type check and run a TypeScript script.
///
/// The script is type checked with [`pctx_checker::check`]; if there are relevant diagnostics
/// it doesn't run. Otherwise it is transpiled with [`transpile`] and run, and its default
/// export becomes [`ExecuteResult::output`].
///
/// # Errors
///
/// Returns `Err` only if internal tooling fails; type errors and runtime errors are captured in
/// the returned [`ExecuteResult`].
///
/// # Example
/// ```rust,no_run
/// use pctx_executor::{execute, ExecuteOptions};
///
/// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
/// let result = execute("const x = 1 + 1; export default x;", ExecuteOptions::new()).await?;
/// assert_eq!(result.output, Some(serde_json::json!(2)));
/// # Ok(())
/// # }
/// ```
#[allow(clippy::unused_async)]
pub async fn execute(code: &str, options: ExecuteOptions) -> Result<ExecuteResult> {
    let _ = (code, options);
    todo!("run the script on Boa")
}

/// Transpile TypeScript to JavaScript.
///
/// # Errors
///
/// Returns [`ExecutorError::Internal`] if the code can't be parsed.
pub fn transpile(code: &str) -> Result<String> {
    let _ = code;
    todo!("transpile with oxc")
}

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests;
