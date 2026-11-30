use std::sync::atomic::{AtomicU8, Ordering};

use app_core::CrossfadeSecs;

/// The live crossfade length, shared between `EnginePlayer`'s `PlayerSettings` setter and
/// its engine-event thread.
///
/// The engine keeps its own copy (that is what `Command::SetCrossfade` is for); this one
/// exists because the *prefetch* has to know about it too — a `QueueNext` that arrives
/// after the overlap should have started leaves the engine with nothing to fade into. Same
/// single-atomic shape and the same reasoning as [`crate::quality_cell::QualityCell`]: read
/// on every position tick, written only when the user moves the control.
pub(crate) struct CrossfadeCell(AtomicU8);

impl CrossfadeCell {
    pub(crate) fn new(crossfade: CrossfadeSecs) -> Self {
        Self(AtomicU8::new(crossfade.secs()))
    }

    pub(crate) fn get(&self) -> CrossfadeSecs {
        CrossfadeSecs::new(self.0.load(Ordering::Relaxed))
    }

    pub(crate) fn set(&self, crossfade: CrossfadeSecs) {
        self.0.store(crossfade.secs(), Ordering::Relaxed);
    }
}

impl Default for CrossfadeCell {
    fn default() -> Self {
        Self::new(CrossfadeSecs::OFF)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_off_and_round_trips_every_length() {
        let cell = CrossfadeCell::default();
        assert_eq!(cell.get(), CrossfadeSecs::OFF);
        for secs in 0..=CrossfadeSecs::MAX_SECS {
            let length = CrossfadeSecs::new(secs);
            cell.set(length);
            assert_eq!(cell.get(), length);
        }
    }

    #[test]
    fn a_change_is_visible_from_another_thread() {
        let cell = std::sync::Arc::new(CrossfadeCell::default());
        cell.set(CrossfadeSecs::new(8));
        let reader = cell.clone();
        let seen = std::thread::spawn(move || reader.get()).join().unwrap();
        assert_eq!(seen.secs(), 8);
    }
}
