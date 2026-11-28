use std::sync::Arc;

use app_core::Services;
use app_settings::{QueueSnapshot, SettingsHub};
use futures_util::StreamExt;
use gpui::Context;

use crate::app::AppShell;

/// Saves the queue so the next run can come back to it.
///
/// Driven off `Player::subscribe()` rather than a timer, because the player already
/// pushes a snapshot after every state change — but writing a file on *every* position
/// tick (four a second) would be absurd, so a snapshot is only written when something
/// worth restoring changed: the queue itself, which track is playing, or the position
/// crossing another `POSITION_GRANULARITY_SECS`.
///
/// There is no "on exit" hook: gpui gives no reliable one, and a periodic save is what
/// survives a crash or a `SIGKILL` anyway. The cost of the coarse position is at most
/// `POSITION_GRANULARITY_SECS` of replay, which is the right trade for not writing a
/// file every 250 ms.
const POSITION_GRANULARITY_SECS: u64 = 5;

/// What is worth writing a snapshot over: the context queue's track ids and position
/// within it, the user queue's track ids, and the position bucket.
type DedupKey = (
    Vec<app_core::TrackId>,
    Option<usize>,
    Vec<app_core::TrackId>,
    u64,
);

pub(crate) fn spawn(services: &Services, settings: &Arc<SettingsHub>, cx: &mut Context<AppShell>) {
    let receiver = services.player.subscribe();
    let settings = settings.clone();
    let (tx, mut rx) = futures_channel::mpsc::unbounded();
    std::thread::spawn(move || {
        let mut last: Option<DedupKey> = None;
        while let Ok(state) = receiver.recv() {
            let ids: Vec<app_core::TrackId> =
                state.queue.iter().map(|track| track.id.clone()).collect();
            let user_ids: Vec<app_core::TrackId> = state
                .user_queue
                .iter()
                .map(|track| track.id.clone())
                .collect();
            let bucket = state.position.as_secs() / POSITION_GRANULARITY_SECS;
            let key = (ids, state.queue_index, user_ids, bucket);
            if last.as_ref() == Some(&key) {
                continue;
            }
            last = Some(key);
            if tx.unbounded_send(state).is_err() {
                return;
            }
        }
    });

    cx.spawn(async move |this, cx| {
        while let Some(state) = rx.next().await {
            // Switched off? Then nothing is written and nothing is kept.
            if !settings.current().restore_queue {
                continue;
            }
            // The context comes off the snapshot itself: `PlayerState` carries what the
            // queue was started from (3c added it for the play history), and
            // `restore_queue` sets it too, so a restored queue keeps its own context
            // instead of reverting to `None` on the next save.
            match QueueSnapshot::capture(
                &state.queue,
                state.queue_index,
                state.position,
                &state.context,
                state.context_title.as_deref(),
                &state.user_queue,
            ) {
                Some(snapshot) => {
                    let _ = settings.save_queue(&snapshot);
                }
                // An emptied queue should not leave yesterday's queue on disk.
                None => {
                    let _ = settings.clear_queue();
                }
            }
            if this.update(cx, |_shell, _cx| {}).is_err() {
                return;
            }
        }
    })
    .detach();
}
