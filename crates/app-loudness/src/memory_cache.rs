use std::collections::BTreeMap;
use std::sync::Mutex;

use app_core::{LoudnessCache, TrackId, TrackLoudness};

/// A `LoudnessCache` that never touches disk: tests, `--fake` mode, and the in-memory
/// half of [`crate::FileCache`] (which is this plus a file).
#[derive(Default)]
pub struct MemoryCache {
    entries: Mutex<BTreeMap<String, TrackLoudness>>,
}

impl MemoryCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// How many measurements are held — what a test asserts on instead of reaching into
    /// the map.
    pub fn len(&self) -> usize {
        self.lock().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// `Mutex` poisoning is not a reason to fail: the data behind it is a handful of
    /// numbers, perfectly usable after a panic elsewhere. (Same approach as
    /// `app_settings::MemoryStore` and `playback::StateHub`.)
    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, TrackLoudness>> {
        match self.entries.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

impl LoudnessCache for MemoryCache {
    fn get(&self, track: &TrackId) -> Option<TrackLoudness> {
        self.lock()
            .get(track.as_str())
            .copied()
            .filter(TrackLoudness::is_usable)
    }

    fn store(&self, track: &TrackId, loudness: TrackLoudness) {
        if !loudness.is_usable() || track.as_str().is_empty() {
            return;
        }
        self.lock().insert(track.as_str().to_string(), loudness);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_in_comes_back_out() {
        let cache = MemoryCache::new();
        let track = TrackId::new("t1");
        assert_eq!(cache.get(&track), None);
        cache.store(&track, TrackLoudness::new(-9.03, 0.5));
        assert_eq!(cache.get(&track), Some(TrackLoudness::new(-9.03, 0.5)));
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn a_second_measurement_replaces_the_first() {
        let cache = MemoryCache::new();
        let track = TrackId::new("t1");
        cache.store(&track, TrackLoudness::new(-9.0, 0.5));
        cache.store(&track, TrackLoudness::new(-7.0, 0.8));
        assert_eq!(cache.get(&track), Some(TrackLoudness::new(-7.0, 0.8)));
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn nonsense_is_never_stored() {
        let cache = MemoryCache::new();
        let track = TrackId::new("t1");
        cache.store(&track, TrackLoudness::new(f32::NAN, 0.5));
        cache.store(&TrackId::new(""), TrackLoudness::new(-9.0, 0.5));
        assert!(cache.is_empty());
        assert_eq!(cache.get(&track), None);
    }
}
