//! Type checks and runs TypeScript scripts.
//!
//! [`execute`] type checks a script with [`pctx_checker`], strips its types with oxc
//! ([`transpile`]) and runs it as an ES module on the Boa JavaScript engine. Scripts reach tools
//! through `invokeInternal`, backed by a [`PctxRegistry`]. They have no `fetch` and can't
//! import modules. Each run is limited by [`ExecuteOptions::timeout`] and by a loop iteration
//! limit of 10,000,000.

use pctx_registry::PctxRegistry;
use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime};
use thiserror::Error;
use tracing::{debug, warn};

pub use pctx_checker::{Diagnostic, is_relevant_error};
pub use transpile::transpile;

pub mod events;
mod runtime;
mod transpile;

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

    #[error("Transpile failed: {0}")]
    Transpile(String),

    #[error(transparent)]
    TypeCheck(#[from] pctx_checker::CheckError),
}

/// Type check and run a TypeScript script.
///
/// The script is type checked with [`pctx_checker::check`]; if there are relevant diagnostics
/// it doesn't run. Otherwise it is transpiled with [`transpile`] and run as an ES module on its
/// own thread, and its default export becomes [`ExecuteResult::output`]. Tool calls run on the
/// caller's tokio runtime.
///
/// # Errors
///
/// Returns `Err` only if internal tooling fails; type errors and runtime errors are captured in
/// the returned [`ExecuteResult`].
///
/// # Panics
///
/// Panics if called outside a tokio runtime.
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
pub async fn execute(code: &str, options: ExecuteOptions) -> Result<ExecuteResult> {
    debug!(
        code_length = code.len(),
        "Code submitted for typecheck & execution"
    );
    let started_at = SystemTime::now();

    let typecheck_started_at = SystemTime::now();
    let diagnostics = pctx_checker::check(code, &[])?;
    let typecheck_ended_at = SystemTime::now();

    if !diagnostics.is_empty() {
        let stderr = format_diagnostics(&diagnostics);
        warn!(
            runtime = "type_check",
            diagnostic = %stderr,
            diagnostic_count = diagnostics.len(),
            "Type check failed with diagnostics"
        );
        let events = vec![events::ExecutionEvent::TypeCheck(events::TypeCheckEvent {
            started_at: typecheck_started_at,
            ended_at: typecheck_ended_at,
            outcome: events::TypecheckOutcome::Failed {
                diagnostics: diagnostics.clone(),
            },
        })];
        return Ok(ExecuteResult {
            success: false,
            diagnostics,
            runtime_error: None,
            output: None,
            stdout: String::new(),
            stderr,
            trace: events::ExecutionTrace {
                code: code.to_string(),
                started_at,
                ended_at: SystemTime::now(),
                events,
            },
            registry: options.registry,
        });
    }
    debug!(runtime = "type_check", "Type check passed");

    let run = match transpile(code) {
        Ok(js) => run_on_thread(js, &options).await?,
        Err(e) => {
            warn!(runtime = "execution", error = %e, "Transpilation failed");
            runtime::RunOutput {
                output: None,
                error: Some(ExecutionError {
                    message: e.to_string(),
                    stack: None,
                }),
                stdout: String::new(),
                stderr: String::new(),
            }
        }
    };
    let ended_at = SystemTime::now();

    let mut events = vec![events::ExecutionEvent::TypeCheck(events::TypeCheckEvent {
        started_at: typecheck_started_at,
        ended_at: typecheck_ended_at,
        outcome: events::TypecheckOutcome::Passed,
    })];
    for registry_event in options.registry.trace().events() {
        events.push(match registry_event {
            events::RegistryEvent::McpToolCall(e) => events::ExecutionEvent::McpToolCall(e),
            events::RegistryEvent::CallbackInvocation(e) => {
                events::ExecutionEvent::CallbackInvocation(e)
            }
        });
    }
    events.sort_by_key(events::ExecutionEvent::started_at);

    let stderr = match (&run.error, run.stderr.is_empty()) {
        (Some(error), true) => error.message.clone(),
        _ => run.stderr,
    };
    if let Some(error) = &run.error {
        warn!(runtime = "execution", error = %error.message, "Code execution failed");
    }

    Ok(ExecuteResult {
        success: run.error.is_none(),
        diagnostics: Vec::new(),
        runtime_error: run.error,
        output: run.output,
        stdout: run.stdout,
        stderr,
        trace: events::ExecutionTrace {
            code: code.to_string(),
            started_at,
            ended_at,
            events,
        },
        registry: options.registry,
    })
}

/// Run on a new thread, since a Boa context is not `Send`. If the thread is stuck in
/// synchronous code that no limit stops, the run is reported as timed out and the thread is
/// left to finish on its own.
async fn run_on_thread(js: String, options: &ExecuteOptions) -> Result<runtime::RunOutput> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let registry = options.registry.clone();
    let timeout = options.timeout;
    let host = tokio::runtime::Handle::current();
    std::thread::Builder::new()
        .name("pctx-execute".into())
        .spawn(move || {
            let _ = tx.send(runtime::run(&js, registry, timeout, host));
        })
        .map_err(|e| ExecutorError::Internal(format!("Failed to start execution thread: {e}")))?;

    match tokio::time::timeout(timeout, rx).await {
        Ok(Ok(output)) => Ok(output),
        Ok(Err(_)) => Err(ExecutorError::Internal(
            "Execution thread exited without a result".into(),
        )),
        Err(_) => {
            warn!(timeout_s = timeout.as_secs(), "Execution timed out");
            Ok(runtime::RunOutput {
                output: None,
                error: Some(runtime::timeout_error(timeout)),
                stdout: String::new(),
                stderr: String::new(),
            })
        }
    }
}

/// Diagnostics as `Line L, Column C, TSnnnn: message`, one per line.
fn format_diagnostics(diagnostics: &[Diagnostic]) -> String {
    diagnostics
        .iter()
        .map(|d| {
            let mut parts = Vec::new();
            match (d.line, d.column) {
                (Some(line), Some(col)) => parts.push(format!("Line {line}, Column {col}")),
                (Some(line), None) => parts.push(format!("Line {line}")),
                _ => {}
            }
            if let Some(code) = d.code {
                parts.push(format!("TS{code}"));
            }
            let message = d.message.trim();
            if parts.is_empty() {
                message.to_string()
            } else {
                format!("{}: {message}", parts.join(", "))
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests;
