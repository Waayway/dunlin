use std::sync::atomic::{AtomicBool, Ordering};

/// Whether autoplay (phase 25/D18) is on, shared between `EnginePlayer`'s `Player`
/// methods and its event thread — same shape as `AudioCacheCell`, except the default is
/// `true`: a fresh install keeps playing recommendations when a queue ends, and only an
/// explicit setting change turns that off.
pub(crate) struct AutoplayCell(AtomicBool);

impl AutoplayCell {
    pub(crate) fn get(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    pub(crate) fn set(&self, enabled: bool) {
        self.0.store(enabled, Ordering::Relaxed);
    }
}

impl Default for AutoplayCell {
    fn default() -> Self {
        Self(AtomicBool::new(true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_by_default_and_round_trips_both_values() {
        let cell = AutoplayCell::default();
        assert!(cell.get());
        cell.set(false);
        assert!(!cell.get());
        cell.set(true);
        assert!(cell.get());
    }
}
