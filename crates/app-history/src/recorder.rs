use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use app_core::{ListenWatch, ObservedListen, Play, PlayHistory, Player};

/// How long the thread waits for the next snapshot before re-checking the stop flag.
const TICK: Duration = Duration::from_millis(100);

/// A running recorder. Dropping it stops the thread; `shutdown` does the same and waits.
#[derive(Debug)]
pub struct RecorderHandle {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl RecorderHandle {
    pub fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for RecorderHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Records a play whenever one counts as a listen.
///
/// One thread, one subscription to `Player::subscribe()`, and `app_core::ListenWatch`
/// deciding what the snapshots mean — the same `ListenTracker` threshold the play
/// reporting uses, reused rather than restated. Nothing here calls back into the player,
/// so it can never hold playback up; a write that fails is logged and dropped, because a
/// history row is not worth surfacing an error for.
pub fn start(
    player: Arc<dyn Player>,
    history: Arc<dyn PlayHistory>,
) -> std::io::Result<RecorderHandle> {
    let snapshots = player.subscribe();
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = stop.clone();
    let thread = std::thread::Builder::new()
        .name("dunlin-history".to_string())
        .spawn(move || {
            let mut watch = ListenWatch::new();
            while !thread_stop.load(Ordering::Relaxed) {
                match snapshots.recv_timeout(TICK) {
                    Ok(state) => {
                        if let Some(observed) = watch.observe(&state, now_millis()) {
                            // This is the recorder's own thread, so blocking on the
                            // write is exactly what it is here for.
                            if let Err(err) = pollster::block_on(history.record(to_play(&observed)))
                            {
                                tracing::warn!(error = %err, "could not record a play");
                            }
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    // The player is gone: nothing more will ever arrive.
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        })?;
    Ok(RecorderHandle {
        stop,
        thread: Some(thread),
    })
}

/// A listen as a history row. `played_at` is when the track *started*, not when it
/// crossed the threshold, so the list reads in the order things were played.
pub fn to_play(observed: &ObservedListen) -> Play {
    let track = &observed.track;
    Play {
        track: track.id.clone(),
        title: track.title.clone(),
        artist_id: track.artist_id.clone(),
        artist_name: track.artist_name.clone(),
        album_id: track.album_id.clone(),
        album_title: track.album_title.clone(),
        cover: track.cover.clone(),
        duration: track.duration,
        quality: track.quality,
        played_at: observed.listen.start_timestamp_ms / 1_000,
        listened_secs: observed
            .listen
            .end_position
            .as_secs()
            .saturating_sub(observed.listen.start_position.as_secs()),
        context: observed.listen.context.clone(),
    }
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_millis() as u64)
        .unwrap_or_default()
}
