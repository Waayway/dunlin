use std::sync::atomic::{AtomicBool, Ordering};

use app_core::BufferAhead;

/// The live buffer-ahead setting, shared between `EnginePlayer`'s `Player` methods and
/// its event thread — same shape and reason as `QualityCell`: read on every resolve
/// (including from the prefetch path), written only from the settings page.
pub(crate) struct BufferAheadCell(AtomicBool);

impl BufferAheadCell {
    pub(crate) fn new(ahead: BufferAhead) -> Self {
        Self(AtomicBool::new(ahead == BufferAhead::Long))
    }

    pub(crate) fn get(&self) -> BufferAhead {
        if self.0.load(Ordering::Relaxed) {
            BufferAhead::Long
        } else {
            BufferAhead::Standard
        }
    }

    pub(crate) fn set(&self, ahead: BufferAhead) {
        self.0.store(ahead == BufferAhead::Long, Ordering::Relaxed);
    }
}

impl Default for BufferAheadCell {
    fn default() -> Self {
        Self::new(BufferAhead::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_long_and_round_trips_both_values() {
        let cell = BufferAheadCell::default();
        assert_eq!(cell.get(), BufferAhead::Long);

        cell.set(BufferAhead::Standard);
        assert_eq!(cell.get(), BufferAhead::Standard);

        cell.set(BufferAhead::Long);
        assert_eq!(cell.get(), BufferAhead::Long);
    }

    #[test]
    fn a_change_is_visible_from_another_thread() {
        let cell = std::sync::Arc::new(BufferAheadCell::new(BufferAhead::Long));
        cell.set(BufferAhead::Standard);
        let reader = cell.clone();
        let seen = std::thread::spawn(move || reader.get()).join().unwrap();
        assert_eq!(seen, BufferAhead::Standard);
    }
}
