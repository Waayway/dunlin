//! Bridges `tidal-api`'s async work (reqwest HTTP calls, `tokio::time` waits inside
//! `tidlers`) to gpui's own executor, deliberately: gpui has no Tokio reactor of its own,
//! and `tidlers` needs one for every network call.
//!
//! The approach: one multi-thread Tokio runtime, started once at startup and kept alive
//! on a dedicated background OS thread for the life of the process (that thread just
//! blocks forever on a pending future so the runtime's reactor keeps running). UI code
//! never touches that runtime directly — it goes through `app_core::BackgroundRuntime`,
//! implemented here as [`TokioRuntimeBridge`] wrapping a `tokio::runtime::Handle`.
//! `AppShell` (in `app-ui`) calls `services.background.run(future)`, which submits the
//! future to the Tokio runtime via `Handle::spawn` and returns a plain `Future` that
//! resolves once that task completes — awaiting *that* returned future is safe from any
//! executor (including gpui's `cx.spawn`, which is what `app-ui` actually uses), because
//! polling a `JoinHandle` only waits on a completion notification; it does not itself
//! need to run inside the Tokio runtime. This keeps the gpui UI thread free: it spawns
//! the work and comes back to rendering immediately, then re-renders (via `cx.notify()`)
//! once the awaited `JoinHandle` resolves.

use app_core::{BackgroundRuntime, BoxFuture};

pub struct TokioRuntimeBridge {
    handle: tokio::runtime::Handle,
}

impl TokioRuntimeBridge {
    /// Starts the background Tokio runtime on a dedicated thread and returns a bridge to
    /// it. The runtime (and its thread) live for the rest of the process.
    pub fn start() -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("failed to start the background tokio runtime");
        let handle = runtime.handle().clone();
        std::thread::Builder::new()
            .name("tidal-tokio".to_string())
            .spawn(move || runtime.block_on(std::future::pending::<()>()))
            .expect("failed to start the tokio runtime thread");
        Self { handle }
    }

    /// Fire-and-forget: runs `future` on the background runtime without anything
    /// awaiting its completion. Used for the best-effort country-code refresh right
    /// after startup, before any gpui entity (and so any `cx.spawn`) exists yet.
    pub fn spawn_detached(&self, future: BoxFuture<'static, ()>) {
        self.handle.spawn(future);
    }

    /// The runtime handle itself, for a component that needs to submit its own work to
    /// this runtime directly (`tidal_api::TidalPlayReporter`, which fires a report with
    /// `Handle::spawn` rather than through `BackgroundRuntime` — see its doc comment for
    /// why: nothing would poll `BackgroundRuntime::run`'s returned future for a report
    /// triggered reactively from `playback::EnginePlayer`'s own event thread).
    pub fn handle(&self) -> tokio::runtime::Handle {
        self.handle.clone()
    }
}

impl BackgroundRuntime for TokioRuntimeBridge {
    fn run(&self, future: BoxFuture<'static, ()>) -> BoxFuture<'static, ()> {
        let handle = self.handle.clone();
        Box::pin(async move {
            let _ = handle.spawn(future).await;
        })
    }
}
