use std::future::Future;

use tokio::runtime::Runtime;

use crate::error::DunlinError;

/// The async runtime a [`DunlinCore`](crate::DunlinCore) owns.
///
/// Every exported method is `async`: the foreign side (a Kotlin `suspend fun`, a Swift
/// `await`) polls the returned future, so no UI thread is ever blocked. But the *work*
/// has to run somewhere with a reactor — `tidal-api` is `reqwest` over `rustls` and the
/// SQLite writes block — so each call is spawned onto this runtime and the exported
/// method only awaits the join handle.
///
/// One runtime per object, not a global: the object's lifetime is the app's, a shell can
/// hold two (a real one and a `fake`) without them sharing threads, and dropping the
/// object shuts its threads down.
pub struct CoreRuntime {
    /// `Option` only so [`Drop`] can take the runtime out of it; it is `Some` for the
    /// whole of the object's life.
    runtime: Option<Runtime>,
}

/// Dropping a `tokio::runtime::Runtime` *blocks* until its worker threads have stopped,
/// and tokio panics outright if that happens inside an async context. Neither is
/// acceptable here: a `DunlinCore` is released by a Kotlin cleaner or a Swift `deinit`,
/// from a thread this crate knows nothing about and quite possibly from inside a
/// coroutine. So the shutdown is handed to the background and the drop returns at once.
impl Drop for CoreRuntime {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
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
            .thread_name("dunlin-ffi")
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
}
