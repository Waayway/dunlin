use std::time::{Duration, Instant};

use super::fade::{FADE, fade_position};
use super::mode::SleepMode;
use app_core::volume::clamp_position;

/// What the caller knows at the moment it ticks the timer. Everything the timer needs
/// from the outside world arrives here, which is why it owns no clock and no player:
/// the tests hand it a fake clock's instants and nothing ever waits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SleepTick {
    pub now: Instant,
    /// How much of the current track is still to play, or `None` when nothing is
    /// playing at all. Only [`SleepMode::EndOfTrack`] reads it.
    pub track_remaining: Option<Duration>,
    /// Where the volume slider sits right now (an `app_core::volume` position). The
    /// fade starts from this and puts it back afterwards, so a volume change made
    /// during a long countdown is respected rather than overwritten.
    pub volume_position: f32,
}

/// What the caller must do about this tick. Total: every state of the timer maps onto
/// exactly one of these, so a driver that matches all four cannot miss a case.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SleepAction {
    /// No timer armed. Nothing to do, and nothing to tick again for.
    Idle,
    /// Counting down, still outside the fade window. `restore` is set only when a fade
    /// had already begun and the deadline then moved back out of reach (seeking
    /// backwards under `EndOfTrack`): put that slider position back.
    Counting {
        remaining: Duration,
        restore: Option<f32>,
    },
    /// Inside the final fade: put the volume slider at `position`.
    Fade { remaining: Duration, position: f32 },
    /// Time is up — pause, then put `restore` back as the volume. `restore` is set
    /// exactly when the fade had started, which is the only case where the timer moved
    /// the volume at all. The timer disarms itself: this is reported once.
    Expired { restore: Option<f32> },
}

/// The sleep timer's whole state: at most one armed countdown.
///
/// Shared, not UI state — the desktop shell owns one per session today and the mobile
/// shells will own one each later. Deliberately not persisted: a timer that survived a
/// restart would silence a fresh session for reasons the user could no longer see.
#[derive(Debug, Default)]
pub struct SleepTimer {
    armed: Option<Armed>,
}

#[derive(Debug)]
struct Armed {
    mode: SleepMode,
    /// When the countdown runs out. `None` for [`SleepMode::EndOfTrack`], whose
    /// remaining time comes from the track on every tick instead.
    deadline: Option<Instant>,
    /// The slider position the fade started from, set the first time a tick lands
    /// inside the fade window. `None` means the timer has not touched the volume yet
    /// and so has nothing to put back.
    fade_from: Option<f32>,
}

impl SleepTimer {
    pub fn new() -> Self {
        Self::default()
    }

    /// The armed mode, for the UI's "the timer is on, and it is this one" state.
    pub fn mode(&self) -> Option<SleepMode> {
        self.armed.as_ref().map(|armed| armed.mode)
    }

    pub fn is_armed(&self) -> bool {
        self.armed.is_some()
    }

    /// Arms (or re-arms) the timer. Re-arming starts the countdown over from `now` and
    /// forgets any fade in progress, so picking a new preset mid-fade is a fresh start
    /// — the caller gets the volume to put back, exactly as from [`Self::cancel`].
    pub fn arm(&mut self, mode: SleepMode, now: Instant) -> Option<f32> {
        let restore = self.cancel();
        self.armed = Some(Armed {
            mode,
            deadline: match mode {
                SleepMode::After(duration) => Some(now + duration),
                SleepMode::EndOfTrack => None,
            },
            fade_from: None,
        });
        restore
    }

    /// Turns the timer off, handing back the slider position to put back if a fade had
    /// already pulled the volume down. `None` when nothing was armed, or when the
    /// countdown had not reached its fade yet (nothing to undo).
    pub fn cancel(&mut self) -> Option<f32> {
        self.armed.take().and_then(|armed| armed.fade_from)
    }

    /// The user pressed play themselves. Cancels a timer that is **already fading** —
    /// a fade the listener interrupts means they are awake and want the music back, so
    /// the volume goes back up and the countdown is dropped — and leaves a countdown
    /// that has not reached its fade alone.
    ///
    /// Not "cancel on any play": arming a timer while paused and then pressing play is
    /// the ordinary way to use this, and a play press that threw the timer away would
    /// make that flow impossible. Pausing and resuming halfway through an hour's
    /// countdown is the same situation one tick smaller.
    pub fn on_manual_play(&mut self) -> Option<f32> {
        if self.fading() {
            return self.cancel();
        }
        None
    }

    /// How long the armed timer still has, for the UI's readout. `None` when nothing is
    /// armed (or when an `EndOfTrack` timer has no track left, which the next
    /// [`Self::poll`] turns into an expiry).
    pub fn remaining(&self, tick: SleepTick) -> Option<Duration> {
        self.armed.as_ref().and_then(|armed| armed.remaining(tick))
    }

    /// One tick. The only method that changes the timer's mind about anything: it opens
    /// the fade, and it disarms the timer on expiry.
    pub fn poll(&mut self, tick: SleepTick) -> SleepAction {
        let Some(armed) = self.armed.as_mut() else {
            return SleepAction::Idle;
        };
        // No remaining time at all under `EndOfTrack` means there is no track left to
        // finish (the queue ran out, or the user stopped it): the timer has got what it
        // was waiting for.
        let Some(remaining) = armed.remaining(tick) else {
            return self.expire();
        };
        if remaining.is_zero() {
            return self.expire();
        }
        if remaining > FADE {
            return SleepAction::Counting {
                remaining,
                restore: armed.fade_from.take(),
            };
        }
        let from = *armed
            .fade_from
            .get_or_insert(clamp_position(tick.volume_position));
        SleepAction::Fade {
            remaining,
            position: fade_position(from, remaining),
        }
    }

    fn fading(&self) -> bool {
        self.armed
            .as_ref()
            .is_some_and(|armed| armed.fade_from.is_some())
    }

    fn expire(&mut self) -> SleepAction {
        SleepAction::Expired {
            restore: self.cancel(),
        }
    }
}

impl Armed {
    fn remaining(&self, tick: SleepTick) -> Option<Duration> {
        match self.mode {
            SleepMode::After(_) => Some(self.deadline.map_or(Duration::ZERO, |deadline| {
                deadline.saturating_duration_since(tick.now)
            })),
            SleepMode::EndOfTrack => tick.track_remaining,
        }
    }
}
