use std::sync::atomic::{AtomicU8, Ordering};

use app_core::PlaybackSpeed;

/// The live playback speed, shared between `EnginePlayer::set_speed` and its
/// engine-event thread.
///
/// The engine keeps its own copy (that is what `Command::SetSpeed` is for); this one
/// exists because the *prefetch* has to know about it too: its lead times are wall-clock
/// (a resolve is a network call) while the position it compares them against is track
/// time, so at 2x the next track has to be queued twice as far from the end. Same
/// single-atomic shape and the same reasoning as [`crate::crossfade_cell::CrossfadeCell`]:
/// read on every position tick, written only when the listener moves the control.
pub(crate) struct SpeedCell(AtomicU8);

impl SpeedCell {
    pub(crate) fn new(speed: PlaybackSpeed) -> Self {
        Self(AtomicU8::new(steps(speed)))
    }

    pub(crate) fn get(&self) -> PlaybackSpeed {
        from_steps(self.0.load(Ordering::Relaxed))
    }

    pub(crate) fn set(&self, speed: PlaybackSpeed) {
        self.0.store(steps(speed), Ordering::Relaxed);
    }
}

impl Default for SpeedCell {
    fn default() -> Self {
        Self::new(PlaybackSpeed::NORMAL)
    }
}

/// `PlaybackSpeed` keeps its 0.05 grid to itself, so the atomic holds the count of
/// hundredths (50..=200) and these two put it back. Exact in both directions: every
/// value on the grid is a whole number of hundredths.
fn steps(speed: PlaybackSpeed) -> u8 {
    (speed.as_f32() * 100.0).round() as u8
}

fn from_steps(hundredths: u8) -> PlaybackSpeed {
    PlaybackSpeed::from_f32(f32::from(hundredths) / 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_at_normal_speed_and_round_trips_every_step() {
        let cell = SpeedCell::default();
        assert_eq!(cell.get(), PlaybackSpeed::NORMAL);

        let mut speed = PlaybackSpeed::MIN;
        loop {
            cell.set(speed);
            assert_eq!(cell.get(), speed, "{}", speed.label());
            if speed == PlaybackSpeed::MAX {
                break;
            }
            speed = speed.stepped(1);
        }
    }

    #[test]
    fn a_change_is_visible_from_another_thread() {
        let cell = std::sync::Arc::new(SpeedCell::default());
        cell.set(PlaybackSpeed::MAX);
        let reader = cell.clone();
        let seen = std::thread::spawn(move || reader.get()).join().unwrap();
        assert_eq!(seen, PlaybackSpeed::MAX);
    }
}
