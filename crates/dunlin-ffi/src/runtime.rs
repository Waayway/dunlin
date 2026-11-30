use std::future::Future;
use std::time::Duration;

use app_core::{BackgroundRuntime, BoxFuture};
use tokio::runtime::Runtime;

use crate::error::DunlinError;

/// How long a dropped [`CoreRuntime`] waits for its tasks before giving up on them.
///
/// Short on purpose. The things that can still be running are an HTTP request with its own
/// timeout, a SQLite write of one row, and the engine's command channel — none of which
/// should need a second, and a shell releasing the core (a Kotlin cleaner, an app going
/// away) must not be held up by a stuck socket. Tasks still running when it expires are
/// abandoned: their threads are detached and the process reclaims them, which is the same
/// deal `shutdown_background` offers, just after a wait rather than instead of one.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(2);

/// The async runtime a [`DunlinCore`](crate::DunlinCore) owns — and, since phase 9g, the
/// [`BackgroundRuntime`] the shared core dispatches its own work through.
///
/// **One runtime per core object, serving two callers.** Every exported method is `async`:
/// the foreign side (a Kotlin `suspend fun`, a Swift `await`) polls the returned future, so
/// no UI thread is ever blocked. But the *work* has to run somewhere with a reactor —
/// `tidal-api` is `reqwest` over `rustls` and the SQLite writes block — so each call is
/// spawned onto this runtime with [`CoreRuntime::run`] and the exported method only awaits
/// the join handle. Separately, the core's own services (`Session` actions, the play
/// reporter) ask `Services::background` for a place to run; on the desktop that is
/// `crates/dunlin`'s `TokioRuntimeBridge` over a runtime that lives as long as the process,
/// and here it is this same object through the [`BackgroundRuntime`] impl below. **This is
/// the one place that is documented**: there is no second runtime on mobile, and a future
/// reader looking for "which runtime runs the core's background work on Android" should
/// find this paragraph and stop.
///
/// Not a global, so a shell can hold two cores (a real one and a `fake`) without them
/// sharing threads, and so dropping a core takes its threads with it.
pub struct CoreRuntime {
    /// `Option` only so [`Drop`] can take the runtime out of it; it is `Some` for the
    /// whole of the object's life.
    runtime: Option<Runtime>,
}

/// Dropping a `tokio::runtime::Runtime` blocks until its worker threads have stopped, and
/// tokio refuses to do that inside an async context. A `DunlinCore` is released by a
/// Kotlin cleaner or a Swift `deinit`, from a thread this crate knows nothing about and
/// quite possibly from inside a coroutine, so both cases are handled explicitly:
///
/// - **off a runtime** (the normal case: a cleaner thread, a test): wait up to
///   [`SHUTDOWN_TIMEOUT`]. Blocking work already in flight runs to completion; async tasks
///   are cancelled at their next await point, which is tokio's shutdown semantics and not
///   something this type can change. The worker threads exit; measured on this host they
///   are usually gone before the drop returns and occasionally a millisecond or two after,
///   so `tests/shutdown.rs` allows a bounded wait rather than claiming more than is true.
/// - **inside a runtime**: hand the shutdown to the background and return at once, because
///   blocking there is not allowed and panicking in a `Drop` across an FFI boundary is the
///   worst of the available outcomes.
impl Drop for CoreRuntime {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            if tokio::runtime::Handle::try_current().is_ok() {
                runtime.shutdown_background();
            } else {
                runtime.shutdown_timeout(SHUTDOWN_TIMEOUT);
            }
        }
    }
}

impl CoreRuntime {
    /// A multi-threaded runtime. Fails only if the OS refuses the threads, which is
    /// reported rather than panicked on: a phone under memory pressure should fail the
    /// constructor, not the process.
    pub fn new() -> Result<Self, DunlinError> {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .thread_name(THREAD_NAME)
            .build()
            .map(|runtime| Self {
                runtime: Some(runtime),
            })
            .map_err(|error| DunlinError::Other {
                message: format!("could not start the async runtime: {error}"),
            })
    }

    /// Runs `future` on this runtime and awaits its result. A task that panicked (or was
    /// cancelled by the runtime shutting down) comes back as a [`DunlinError`] rather
    /// than unwinding into Kotlin or Swift, where there is nothing to catch it.
    pub async fn run<T, E, F>(&self, future: F) -> Result<T, DunlinError>
    where
        F: Future<Output = Result<T, E>> + Send + 'static,
        T: Send + 'static,
        E: Into<DunlinError> + Send + 'static,
    {
        let Some(runtime) = self.runtime.as_ref() else {
            // Unreachable: the runtime is only taken in `Drop`.
            return Err(DunlinError::Other {
                message: "the async runtime has shut down".to_string(),
            });
        };
        match runtime.spawn(future).await {
            Ok(result) => result.map_err(Into::into),
            Err(error) => Err(DunlinError::Other {
                message: format!("the call did not finish: {error}"),
            }),
        }
    }

    /// Fire-and-forget on this runtime, for the one caller with nothing to await: the
    /// country-code refresh after a session is restored, exactly as the desktop's
    /// `TokioRuntimeBridge::spawn_detached` does it.
    pub fn spawn_detached(&self, future: BoxFuture<'static, ()>) {
        if let Some(runtime) = self.runtime.as_ref() {
            runtime.spawn(future);
        }
    }

    /// The runtime handle, for a component that submits its own work (
    /// `tidal_api::TidalPlayReporter` fires a report with `Handle::spawn`, because nothing
    /// would poll a [`BackgroundRuntime::run`] future for a report triggered from the
    /// engine's event thread).
    pub fn handle(&self) -> Option<tokio::runtime::Handle> {
        self.runtime
            .as_ref()
            .map(|runtime| runtime.handle().clone())
    }
}

/// The name every worker thread of a core's runtime carries. `tests/shutdown.rs` counts
/// threads by it, so it is a constant rather than a literal in the builder.
pub(crate) const THREAD_NAME: &str = "dunlin-ffi";

/// The shared core's own background dispatcher. `run` returns a future that resolves when
/// the task does, and awaiting it is safe from any executor: polling a `JoinHandle` only
/// waits for a completion notification, it does not need to be inside the runtime.
impl BackgroundRuntime for CoreRuntime {
    fn run(&self, future: BoxFuture<'static, ()>) -> BoxFuture<'static, ()> {
        let Some(handle) = self.handle() else {
            return Box::pin(std::future::ready(()));
        };
        Box::pin(async move {
            let _ = handle.spawn(future).await;
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Instant;

    use super::*;

    /// The core's background dispatcher really runs the work and the returned future
    /// resolves after it, which is what `app-ui` and the session actions rely on.
    #[test]
    fn the_background_impl_runs_a_future_and_resolves_after_it() {
        let runtime = CoreRuntime::new().expect("a runtime");
        let ran = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&ran);
        pollster::block_on(BackgroundRuntime::run(
            &runtime,
            Box::pin(async move {
                flag.store(true, Ordering::SeqCst);
            }),
        ));
        assert!(ran.load(Ordering::SeqCst));
    }

    /// The drop really waits. Blocking work already running — which is what a SQLite
    /// write or a `reqwest` call mid-flight is — gets to finish before the drop returns.
    /// This is the half `shutdown_background()` did not do, and the reason the shutdown
    /// changed in phase 9g.
    #[test]
    fn dropping_waits_for_blocking_work_already_running() {
        let finished = Arc::new(AtomicBool::new(false));
        let runtime = CoreRuntime::new().expect("a runtime");
        let handle = runtime.handle().expect("the runtime is live");
        handle.spawn_blocking({
            let finished = Arc::clone(&finished);
            move || {
                std::thread::sleep(Duration::from_millis(300));
                finished.store(true, Ordering::SeqCst);
            }
        });
        // Let the blocking pool pick the task up; without this the drop could legitimately
        // cancel work that has not started.
        std::thread::sleep(Duration::from_millis(50));
        let started = Instant::now();
        drop(runtime);
        assert!(
            finished.load(Ordering::SeqCst),
            "the drop returned after {:?} without waiting for work in flight",
            started.elapsed()
        );
    }

    /// The bound is a bound. Work that will not finish must not hold a drop open for
    /// ever, and must not panic on the way out either.
    #[test]
    fn work_that_never_finishes_does_not_hold_the_drop_open() {
        let finished = Arc::new(AtomicBool::new(false));
        let runtime = CoreRuntime::new().expect("a runtime");
        let handle = runtime.handle().expect("the runtime is live");
        handle.spawn_blocking({
            let finished = Arc::clone(&finished);
            move || {
                std::thread::sleep(Duration::from_secs(60));
                finished.store(true, Ordering::SeqCst);
            }
        });
        std::thread::sleep(Duration::from_millis(50));
        let started = Instant::now();
        drop(runtime);
        let waited = started.elapsed();
        assert!(
            waited < SHUTDOWN_TIMEOUT * 2,
            "the drop waited {waited:?} for work that sleeps for a minute"
        );
        assert!(
            !finished.load(Ordering::SeqCst),
            "the sleeping work somehow ran to completion"
        );
    }

    /// Dropped from inside an async context the shutdown cannot block, so it is handed to
    /// the background instead — and must still not panic, which is the whole reason this
    /// branch exists.
    #[tokio::test]
    async fn dropping_inside_a_runtime_does_not_panic() {
        let runtime = CoreRuntime::new().expect("a runtime");
        let _ = runtime.handle().map(|handle| handle.spawn(async {}));
        drop(runtime);
    }
}
