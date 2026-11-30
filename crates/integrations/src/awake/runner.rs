use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use app_core::Player;

use crate::awake::error::AwakeError;
use crate::awake::inhibitor::Inhibitor;
use crate::awake::keeper::AwakeKeeper;

/// How long the thread waits for a player update before re-checking the stop flag and
/// the enabled flag. Same 200 ms the MPRIS server's thread uses.
const POLL: Duration = Duration::from_millis(200);

/// A running keep-awake watcher. Dropping it (or `shutdown`) stops the thread, which
/// drops the keeper, which releases the inhibitor.
#[derive(Debug)]
pub struct AwakeHandle {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl AwakeHandle {
    /// Stops the thread and waits for it, so the inhibitor is provably gone by the time
    /// this returns. Idempotent.
    pub fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::warn!("the keep-awake thread panicked");
        }
    }
}

impl Drop for AwakeHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Watches the player and holds `inhibitor` while it plays.
///
/// `enabled` is the user's setting, read on every state change and on every poll, so
/// turning it off releases a held inhibitor within `POLL` without restarting anything.
pub fn start(
    player: Arc<dyn Player>,
    inhibitor: Arc<dyn Inhibitor>,
    enabled: Arc<AtomicBool>,
) -> Result<AwakeHandle, AwakeError> {
    // Subscribed before the thread exists, so a state change between the first snapshot
    // and the subscription cannot be missed (`mpris::server::start` does the same).
    let updates = player.subscribe();
    let first = player.state().status;
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = Arc::clone(&stop);

    let thread = thread::Builder::new()
        .name("dunlin-keep-awake".to_string())
        .spawn(move || {
            let mut keeper = AwakeKeeper::new(inhibitor, enabled);
            keeper.apply(first);
            loop {
                if thread_stop.load(Ordering::Relaxed) {
                    return;
                }
                match updates.recv_timeout(POLL) {
                    Ok(state) => keeper.apply(state.status),
                    // No update in this window: the setting may still have changed, and
                    // `apply` is what notices that.
                    Err(RecvTimeoutError::Timeout) => keeper.reapply(),
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        })
        .map_err(|err| AwakeError::Thread(err.to_string()))?;

    Ok(AwakeHandle {
        stop,
        thread: Some(thread),
    })
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use app_core::PlaybackStatus;
    use app_fakes::FakePlayer;

    use super::*;
    use crate::awake::noop::NoInhibitor;

    /// Starts and stops cleanly against the fake player: no bus, no sound card. What the
    /// *policy* does is `keeper.rs`'s tests; this is about the thread's lifecycle.
    #[test]
    fn the_watcher_starts_and_stops_without_a_system_bus() {
        let player: Arc<dyn Player> = Arc::new(FakePlayer::new());
        let mut handle = start(
            player.clone(),
            Arc::new(NoInhibitor),
            Arc::new(AtomicBool::new(true)),
        )
        .expect("the thread starts");
        assert_eq!(player.state().status, PlaybackStatus::Stopped);

        let started = Instant::now();
        handle.shutdown();
        handle.shutdown();
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "shutdown must not wait on a full poll cycle to notice the stop flag"
        );
    }
}
