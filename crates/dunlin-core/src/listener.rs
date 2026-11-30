use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::Core;
use crate::dto::PlayerSnapshot;

/// How long the pump thread sleeps between steps. Short enough that a fade reads as
/// smooth and a transport press feels immediate, long enough to cost nothing.
const TICK: Duration = Duration::from_millis(100);

/// Where player snapshots go. The Kotlin side turns one of these into a `Flow`, the
/// Swift side into an `AsyncStream`; a Rust caller can implement it directly.
///
/// `on_state` is called on the facade's own thread and must not block for long: it is
/// the same thread the sleep timer's fade is driven from.
pub trait PlayerListener: Send + Sync {
    fn on_state(&self, snapshot: PlayerSnapshot);
}

/// A running subscription. Dropping it stops the thread; [`Subscription::cancel`] does
/// the same and waits, which is what a shell's `onCleared`/`deinit` wants.
#[derive(Debug)]
pub struct Subscription {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Subscription {
    pub fn cancel(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl Core {
    /// Pushes a snapshot to `listener` whenever anything changes, and drives the
    /// facade's own clock (the listen watch and the sleep timer) while it does.
    ///
    /// One thread per subscription, and the first snapshot is sent immediately — the
    /// Android contract says the state flow "always emits once on collection", and a
    /// shell that had to wait for the first change would render an empty player bar.
    ///
    /// Takes an `Arc<Self>` rather than `&self` because the thread outlives the call.
    /// Errors from `std::thread` are reported rather than panicked on: a device out of
    /// threads should fail the subscription, not the app.
    pub fn subscribe(
        core: Arc<Self>,
        listener: Arc<dyn PlayerListener>,
    ) -> std::io::Result<Subscription> {
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        let thread = std::thread::Builder::new()
            .name("dunlin-core-pump".to_string())
            .spawn(move || {
                let mut last: Option<PlayerSnapshot> = None;
                while !thread_stop.load(Ordering::Relaxed) {
                    let outcome = core.pump(Instant::now());
                    if last.as_ref() != Some(&outcome.snapshot) {
                        listener.on_state(outcome.snapshot.clone());
                        last = Some(outcome.snapshot);
                    }
                    std::thread::sleep(TICK);
                }
            })?;
        Ok(Subscription {
            stop,
            thread: Some(thread),
        })
    }
}
