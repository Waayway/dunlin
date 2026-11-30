use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use app_core::PlayerState;
use app_core::volume::position_to_gain;
use app_queue::{SleepAction, SleepTick};

use crate::Core;
use crate::dto::PlayerSnapshot;

/// What one [`Core::pump`] did, beyond producing a snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct PumpOutcome {
    pub snapshot: PlayerSnapshot,
    /// Snapshots taken off the player's channel this time round.
    pub states_seen: usize,
    /// A listen crossed its threshold: it has been written to the local history and
    /// handed to the play reporter.
    pub listen_recorded: bool,
    /// The sleep timer's countdown expired this time round: playback was paused and the
    /// volume put back.
    pub sleep_expired: bool,
}

impl Core {
    /// One step of the facade's own clock: drain the player's snapshot channel, let the
    /// listen watch decide whether anything counted, tick the sleep timer, and build the
    /// snapshot a listener should be told about.
    ///
    /// `now` is handed in rather than read, which is what makes the sleep timer testable
    /// with a fake clock and no waiting (`app_queue`'s timer owns no clock either). A
    /// running app calls this on a short interval — [`Core::subscribe`] does exactly that
    /// on its own thread.
    pub fn pump(&self, now: Instant) -> PumpOutcome {
        let mut states_seen = 0;
        let mut listen_recorded = false;
        loop {
            let received = match self.lock_snapshots().try_recv() {
                Ok(state) => state,
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            };
            states_seen += 1;
            listen_recorded |= self.observe(&received);
        }
        let sleep_expired = self.tick_sleep(&self.services.player.state(), now);
        // Read the state *after* the tick: a fade moves the volume and an expiry pauses,
        // so a snapshot taken before it would be one tick stale in exactly the moments
        // anyone is watching.
        let state = self.services.player.state();
        let (timer, remaining) = self.sleep_state(&state);
        PumpOutcome {
            snapshot: PlayerSnapshot::build(&state, timer, remaining),
            states_seen,
            listen_recorded,
            sleep_expired,
        }
    }

    /// Feeds one snapshot to `app_core::ListenWatch` and, if it made a listen count,
    /// writes the history row and reports the listen.
    ///
    /// The two go together on purpose: the local history and the play reporting share
    /// one threshold (`ListenTracker`'s), so they must share one watch — two would drift
    /// the moment either side changed.
    fn observe(&self, state: &PlayerState) -> bool {
        let observed = {
            let mut watch = match self.watch.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            watch.observe(state, now_millis())
        };
        let Some(observed) = observed else {
            return false;
        };
        let play = app_history::to_play(&observed);
        if let Err(error) = pollster::block_on(self.services.history.record(play)) {
            // A history row is not worth surfacing an error for (the desktop recorder
            // takes the same line): log it and keep playing.
            tracing::warn!(%error, "could not record a play");
        }
        self.reporter.report(observed.listen);
        true
    }

    /// Carries out the sleep timer's action: ride the volume down through the fade, and
    /// on expiry pause and put the volume back. Returns whether it expired.
    fn tick_sleep(&self, state: &PlayerState, now: Instant) -> bool {
        let action = self.lock_sleep().poll(tick_of(state, now));
        match action {
            SleepAction::Idle => false,
            SleepAction::Counting { restore, .. } => {
                self.set_volume_position_blocking(restore);
                false
            }
            SleepAction::Fade { position, .. } => {
                self.set_volume_position_blocking(Some(position));
                false
            }
            SleepAction::Expired { restore } => {
                let _ = pollster::block_on(self.services.player.pause());
                self.set_volume_position_blocking(restore);
                true
            }
        }
    }

    fn set_volume_position_blocking(&self, position: Option<f32>) {
        let Some(position) = position else {
            return;
        };
        if let Err(error) =
            pollster::block_on(self.services.player.set_volume(position_to_gain(position)))
        {
            tracing::warn!(%error, "could not move the volume for the sleep timer");
        }
    }

    fn lock_snapshots(&self) -> std::sync::MutexGuard<'_, std::sync::mpsc::Receiver<PlayerState>> {
        match self.snapshots.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

/// The tick the sleep timer needs, read off the player: how much of the current track is
/// left, and where the volume slider sits.
pub(crate) fn tick_of(state: &PlayerState, now: Instant) -> SleepTick {
    let track_remaining = state.current_track().map(|track| {
        Duration::from_secs(
            track
                .duration
                .as_secs()
                .saturating_sub(state.position.as_secs()),
        )
    });
    SleepTick {
        now,
        track_remaining: track_remaining.filter(|_| state.current_track().is_some()),
        volume_position: app_core::volume::gain_to_position(state.volume),
    }
}

/// Unix milliseconds. The only clock reading in the crate that is not handed in, and it
/// only timestamps a history row.
fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_millis() as u64)
        .unwrap_or_default()
}
