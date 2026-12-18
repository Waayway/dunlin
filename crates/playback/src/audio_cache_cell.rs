use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the local track cache (D17/phase 22b) is on, shared between `EnginePlayer`'s
/// `Player` methods and its event thread — same shape and reason as `BufferAheadCell`:
/// read on every resolve, written only from the settings page. The cache's own byte
/// budget lives on `audio_cache::AudioCache` itself (`set_max_bytes`), not here: that
/// one needs no atomic swap of its own.
#[derive(Default)]
pub(crate) struct AudioCacheCell(AtomicBool);

impl AudioCacheCell {
    pub(crate) fn get(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    pub(crate) fn set(&self, enabled: bool) {
        self.0.store(enabled, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_by_default_and_round_trips_both_values() {
        let cell = AudioCacheCell::default();
        assert!(!cell.get());
        cell.set(true);
        assert!(cell.get());
        cell.set(false);
        assert!(!cell.get());
    }
}
