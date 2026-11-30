//! Runs JavaScript on Boa: a fresh context per run, the prelude in `prelude.js`, and
//! `invokeInternal` backed by a [`PctxRegistry`].
//!
//! A Boa [`Context`] is not `Send`, so each run gets its own OS thread and a current-thread
//! tokio runtime for timers. Tool calls run on the caller's runtime, where the registry's MCP
//! connections and callbacks live.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Once;
use std::task::Poll;
use std::time::Duration;

use boa_engine::builtins::promise::{OperationType, Promise, PromiseState};
use boa_engine::context::HostHooks;
use boa_engine::job::{Job, JobExecutor, NativeAsyncJob, PromiseJob};
use boa_engine::module::IdleModuleLoader;
use boa_engine::object::builtins::JsPromise;
use boa_engine::object::{JsObject, ObjectInitializer};
use boa_engine::property::Attribute;
use boa_engine::{
    Context, JsArgs, JsError, JsNativeError, JsResult, JsValue, Module, NativeFunction, Source,
    js_string,
};
use pctx_registry::PctxRegistry;
use tracing::{debug, warn};

use crate::ExecutionError;

/// Boa's loop iteration limit. Stops busy loops long before the wall-clock timeout in release
/// builds, without slowing normal scripts.
pub(crate) const LOOP_ITERATION_LIMIT: u64 = 10_000_000;

const PRELUDE: &str = include_str!("prelude.js");

/// Boa 0.22 panics with this message when a runtime limit trips in an async module before its
/// first `await`.
const ASYNC_MODULE_PANIC: &str = "async modules cannot directly throw";

pub(crate) struct RunOutput {
    pub(crate) output: Option<serde_json::Value>,
    pub(crate) error: Option<ExecutionError>,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}

/// Per-run host state, stored in the context.
struct State {
    registry: PctxRegistry,
    host: tokio::runtime::Handle,
    stdout: RefCell<Vec<String>>,
    stderr: RefCell<Vec<String>>,
}

/// Run `js` as an ES module and return its default export. Blocking; call it on a thread of
/// its own. `host` is the runtime tool calls are spawned on.
pub(crate) fn run(
    js: &str,
    registry: PctxRegistry,
    timeout: Duration,
    host: tokio::runtime::Handle,
) -> RunOutput {
    install_panic_filter();

    let executor = Rc::new(Executor::default());
    let rejections = Rc::new(RejectionTracker::default());
    let mut ctx = match Context::builder()
        .job_executor(executor.clone())
        .host_hooks(rejections.clone())
        .module_loader(Rc::new(IdleModuleLoader))
        .build()
    {
        Ok(ctx) => ctx,
        Err(e) => return failed(format!("Failed to create the runtime: {e}")),
    };
    ctx.runtime_limits_mut()
        .set_loop_iteration_limit(LOOP_ITERATION_LIMIT);
    ctx.insert_data(State {
        registry,
        host,
        stdout: RefCell::default(),
        stderr: RefCell::default(),
    });
    if let Err(e) = install_prelude(&mut ctx) {
        return failed(format!("Failed to load the runtime prelude: {e}"));
    }

    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => return failed(format!("Failed to create the timer runtime: {e}")),
    };

    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        evaluate(js, &mut ctx, &executor, &rejections, &rt, timeout)
    }))
    .unwrap_or_else(|panic| {
        let text = panic
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| panic.downcast_ref::<&str>().copied())
            .unwrap_or("");
        if text.contains(ASYNC_MODULE_PANIC) && text.contains("LoopIteration") {
            Err(loop_limit_error())
        } else {
            warn!(panic = text, "Runtime panicked");
            Err(ExecutionError {
                message: format!("The runtime failed: {text}"),
                stack: None,
            })
        }
    });

    let state = ctx.get_data::<State>().expect("state is inserted above");
    let (output, error) = match outcome {
        Ok(output) => (output, None),
        Err(error) => (None, Some(error)),
    };
    RunOutput {
        output,
        error,
        stdout: state.stdout.borrow().join("\n"),
        stderr: state.stderr.borrow().join("\n"),
    }
}

fn evaluate(
    js: &str,
    ctx: &mut Context,
    executor: &Rc<Executor>,
    rejections: &RejectionTracker,
    rt: &tokio::runtime::Runtime,
    timeout: Duration,
) -> Result<Option<serde_json::Value>, ExecutionError> {
    let module = Module::parse(Source::from_bytes(js), None, ctx).map_err(|e| describe(e, ctx))?;
    let promise = module.load_link_evaluate(ctx);

    let jobs = {
        let cell = RefCell::new(&mut *ctx);
        let jobs = executor.clone().run_jobs_async(&cell);
        rt.block_on(async { tokio::time::timeout(timeout, jobs).await })
    };
    match jobs {
        Err(_) => return Err(timeout_error(timeout)),
        Ok(Err(e)) => return Err(describe(e, ctx)),
        Ok(Ok(())) => {}
    }

    match promise.state() {
        PromiseState::Fulfilled(_) => {}
        PromiseState::Rejected(reason) => return Err(describe(JsError::from_opaque(reason), ctx)),
        PromiseState::Pending => {
            // Boa drops a loop limit error raised after the module's first `await`, leaving the
            // module pending with nothing left to run.
            return Err(ExecutionError {
                message: format!(
                    "The script stopped before finishing: it either exceeded the loop iteration \
                     limit ({LOOP_ITERATION_LIMIT} iterations) or awaited a promise that never \
                     settles"
                ),
                stack: None,
            });
        }
    }

    if let Some(reason) = rejections.first_unhandled() {
        return Err(describe(JsError::from_opaque(reason), ctx));
    }

    let value = module
        .namespace(ctx)
        .get(js_string!("default"), ctx)
        .map_err(|e| describe(e, ctx))?;
    if value.is_undefined() {
        return Ok(None);
    }
    value
        .to_json(ctx)
        .map(|v| v.map(integers))
        .map_err(|e| describe(e, ctx))
}

/// Boa converts some whole numbers (`Date.now()`, arithmetic results) to JSON as floats, e.g.
/// `300.0`. Store them as integers so hosts and tools see `300`.
fn integers(value: serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    match value {
        Value::Number(n) => match n.as_f64() {
            Some(f) if n.is_f64() && f.fract() == 0.0 && f.abs() < 9_007_199_254_740_992.0 => {
                Value::from(f as i64)
            }
            _ => Value::Number(n),
        },
        Value::Array(items) => Value::Array(items.into_iter().map(integers).collect()),
        Value::Object(map) => {
            Value::Object(map.into_iter().map(|(k, v)| (k, integers(v))).collect())
        }
        other => other,
    }
}

fn install_prelude(ctx: &mut Context) -> JsResult<()> {
    let ops = ObjectInitializer::new(ctx)
        .function(
            NativeFunction::from_async_fn(op_sleep),
            js_string!("sleep"),
            1,
        )
        .function(
            NativeFunction::from_async_fn(op_invoke),
            js_string!("invoke"),
            2,
        )
        .function(
            NativeFunction::from_fn_ptr(op_write),
            js_string!("write"),
            2,
        )
        .build();
    ctx.register_global_property(js_string!("__ops"), ops, Attribute::all())?;
    // Register boa_runtime modules one by one. Never call `boa_runtime::register`: it
    // installs every extension, including `process` (host environment) and `fetch`.
    boa_runtime::text::register(None, ctx)?;
    boa_runtime::base64::register(None, ctx)?;
    boa_runtime::clone::register(None, ctx)?;
    ctx.eval(Source::from_bytes(PRELUDE))?;
    Ok(())
}

fn failed(message: String) -> RunOutput {
    RunOutput {
        output: None,
        error: Some(ExecutionError {
            message,
            stack: None,
        }),
        stdout: String::new(),
        stderr: String::new(),
    }
}

pub(crate) fn timeout_error(timeout: Duration) -> ExecutionError {
    ExecutionError {
        message: format!("Execution exceeded {}s and was stopped", timeout.as_secs()),
        stack: None,
    }
}

fn loop_limit_error() -> ExecutionError {
    ExecutionError {
        message: format!(
            "Execution exceeded the loop iteration limit ({LOOP_ITERATION_LIMIT} iterations) and \
             was stopped"
        ),
        stack: None,
    }
}

/// Turn a thrown value into an [`ExecutionError`]. Errors read as `Name: message`, followed by
/// the stack when there is one.
fn describe(error: JsError, ctx: &mut Context) -> ExecutionError {
    if let Some(engine) = error.as_engine() {
        let text = engine.to_string();
        let message = if text.contains("iteration loops") {
            return loop_limit_error();
        } else if text.contains("recursive calls") {
            "Execution exceeded the recursion limit and was stopped".to_string()
        } else if text.contains("stack size") {
            "Execution exceeded the stack size limit and was stopped".to_string()
        } else {
            text
        };
        return ExecutionError {
            message,
            stack: None,
        };
    }

    let fallback = error.to_string();
    let Ok(value) = error.into_opaque(ctx) else {
        return ExecutionError {
            message: fallback,
            stack: None,
        };
    };
    if let Some(object) = value.as_object()
        && object.is::<boa_engine::builtins::error::Error>()
    {
        let text = |key, ctx: &mut Context| {
            object
                .get(key, ctx)
                .ok()
                .filter(|v| !v.is_undefined())
                .and_then(|v| v.to_string(ctx).ok())
                .map(|s| s.to_std_string_escaped())
        };
        let name = text(js_string!("name"), ctx).unwrap_or_else(|| "Error".into());
        let message = text(js_string!("message"), ctx).unwrap_or_default();
        let stack = text(js_string!("stack"), ctx).filter(|s| !s.trim().is_empty());
        let headline = if message.is_empty() {
            name
        } else {
            format!("{name}: {message}")
        };
        let message = match &stack {
            Some(stack) => format!("{headline}\n{}", stack.trim_end()),
            None => headline,
        };
        return ExecutionError { message, stack };
    }

    let message = value.to_string(ctx).map_or_else(
        |_| value.display().to_string(),
        |s| s.to_std_string_escaped(),
    );
    ExecutionError {
        message: format!("Uncaught {message}"),
        stack: None,
    }
}

#[allow(clippy::unused_async)]
async fn op_sleep(_: &JsValue, args: &[JsValue], ctx: &RefCell<&mut Context>) -> JsResult<JsValue> {
    let ms = args.get_or_undefined(0).to_number(&mut ctx.borrow_mut())?;
    tokio::time::sleep(Duration::from_millis(ms.max(0.0) as u64)).await;
    Ok(JsValue::undefined())
}

async fn op_invoke(
    _: &JsValue,
    args: &[JsValue],
    ctx: &RefCell<&mut Context>,
) -> JsResult<JsValue> {
    let (name, arguments, registry, host) = {
        let c = &mut ctx.borrow_mut();
        let name = args
            .get_or_undefined(0)
            .to_string(c)?
            .to_std_string_escaped();
        let arguments = match args.get_or_undefined(1).to_json(c)?.map(integers) {
            None | Some(serde_json::Value::Null) => None,
            Some(serde_json::Value::Object(map)) => Some(map),
            Some(_) => {
                return Err(JsNativeError::typ()
                    .with_message(format!("arguments for \"{name}\" must be an object"))
                    .into());
            }
        };
        let state = c.get_data::<State>().expect("state is inserted in run");
        (name, arguments, state.registry.clone(), state.host.clone())
    };

    debug!(id = %name, "Invoking registry action");
    let result = host
        .spawn(async move { registry.invoke(&name, arguments).await })
        .await
        .map_err(|e| JsNativeError::error().with_message(format!("Tool call failed: {e}")))?;

    match result {
        Ok(value) => JsValue::from_json(&value, &mut ctx.borrow_mut()),
        Err(e) => Err(JsNativeError::error().with_message(e.to_string()).into()),
    }
}

fn op_write(_: &JsValue, args: &[JsValue], ctx: &mut Context) -> JsResult<JsValue> {
    let fd = args.get_or_undefined(0).to_number(ctx)?;
    let line = args
        .get_or_undefined(1)
        .to_string(ctx)?
        .to_std_string_escaped();
    let state = ctx.get_data::<State>().expect("state is inserted in run");
    let stream = if (fd - 1.0).abs() < f64::EPSILON {
        &state.stdout
    } else {
        &state.stderr
    };
    stream.borrow_mut().push(line);
    Ok(JsValue::undefined())
}

/// Runs promise jobs in order and polls async jobs (timers, tool calls) together, so tool calls
/// overlap. Boa's `SimpleJobExecutor` never yields, so tokio timers would never fire.
#[derive(Default)]
struct Executor {
    promise_jobs: RefCell<VecDeque<PromiseJob>>,
    async_jobs: RefCell<VecDeque<NativeAsyncJob>>,
}

impl JobExecutor for Executor {
    fn enqueue_job(self: Rc<Self>, job: Job, _: &mut Context) {
        match job {
            Job::PromiseJob(job) => self.promise_jobs.borrow_mut().push_back(job),
            Job::AsyncJob(job) => self.async_jobs.borrow_mut().push_back(job),
            _ => {}
        }
    }

    fn run_jobs(self: Rc<Self>, ctx: &mut Context) -> JsResult<()> {
        loop {
            let Some(job) = self.promise_jobs.borrow_mut().pop_front() else {
                return Ok(());
            };
            job.call(ctx)?;
        }
    }

    async fn run_jobs_async(self: Rc<Self>, ctx: &RefCell<&mut Context>) -> JsResult<()> {
        type Pending<'a> = Pin<Box<dyn Future<Output = JsResult<JsValue>> + 'a>>;
        let mut pending: Vec<Pending<'_>> = Vec::new();
        loop {
            self.clone().run_jobs(&mut ctx.borrow_mut())?;
            let new: Vec<_> = self.async_jobs.borrow_mut().drain(..).collect();
            pending.extend(
                new.into_iter()
                    .map(|job| Box::pin(job.call(ctx)) as Pending<'_>),
            );
            if pending.is_empty() {
                return Ok(());
            }
            std::future::poll_fn(|cx| {
                let before = pending.len();
                pending.retain_mut(|f| f.as_mut().poll(cx).is_pending());
                if pending.len() < before {
                    Poll::Ready(())
                } else {
                    Poll::Pending
                }
            })
            .await;
        }
    }
}

/// Tracks promises rejected without a handler, so an unhandled rejection fails the run.
#[derive(Default)]
struct RejectionTracker {
    unhandled: RefCell<Vec<JsObject<Promise>>>,
}

impl RejectionTracker {
    fn first_unhandled(&self) -> Option<JsValue> {
        self.unhandled.borrow().iter().find_map(|promise| {
            match JsPromise::from_object(promise.clone().upcast())
                .ok()?
                .state()
            {
                PromiseState::Rejected(reason) => Some(reason),
                _ => None,
            }
        })
    }
}

impl HostHooks for RejectionTracker {
    fn promise_rejection_tracker(
        &self,
        promise: &JsObject<Promise>,
        operation: OperationType,
        _: &mut Context,
    ) {
        let mut unhandled = self.unhandled.borrow_mut();
        match operation {
            OperationType::Reject => unhandled.push(promise.clone()),
            OperationType::Handle => {
                let promise = promise.clone().upcast();
                unhandled.retain(|p| !JsObject::equals(&p.clone().upcast(), &promise));
            }
        }
    }
}

/// Keep Boa's async-module panic (see [`ASYNC_MODULE_PANIC`]) out of stderr; it is reported as
/// a loop limit error instead. Other panics go to the previous hook.
fn install_panic_filter() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let text = info
                .payload()
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| info.payload().downcast_ref::<&str>().copied())
                .unwrap_or("");
            if !text.contains(ASYNC_MODULE_PANIC) {
                previous(info);
            }
        }));
    });
}
