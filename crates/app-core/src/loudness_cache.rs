use crate::{TrackId, TrackLoudness};

/// Where measured loudness is remembered between plays.
///
/// A track is measured the first time it plays through (there is no way to measure a
/// stream without decoding it, and D2 says no audio is cached), so without this every
/// play would be the unlevelled one. A trait, like every other service in this crate, so
/// `playback` neither knows nor cares whether the value came from a file, from memory or
/// from nothing at all.
///
/// Both methods take `&self` and never fail: they are called from the engine's event
/// thread and from a stream resolve, neither of which has anywhere to put an error or
/// time to wait for a lock it does not already hold.
pub trait LoudnessCache: Send + Sync {
    /// What was measured for this track, if anything. Implementations must not return a
    /// measurement that fails [`TrackLoudness::is_usable`].
    fn get(&self, track: &TrackId) -> Option<TrackLoudness>;

    /// Remembers `loudness` for `track`, replacing an earlier measurement (a remaster
    /// behind the same id is the kind of thing that changes it). A measurement that is
    /// not usable is dropped.
    fn store(&self, track: &TrackId, loudness: TrackLoudness);
}

/// A cache that remembers nothing: every play measures, nothing is ever applied. What
/// `--fake` mode and any build without a writable cache directory get, and what keeps
/// `LoudnessCache` optional for a caller that does not want the feature at all.
pub struct NoLoudnessCache;

impl LoudnessCache for NoLoudnessCache {
    fn get(&self, _track: &TrackId) -> Option<TrackLoudness> {
        None
    }

    fn store(&self, _track: &TrackId, _loudness: TrackLoudness) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_empty_cache_forgets_everything_it_is_told() {
        let cache = NoLoudnessCache;
        let track = TrackId::new("t1");
        cache.store(&track, TrackLoudness::new(-9.0, 0.5));
        assert_eq!(cache.get(&track), None);
    }
}
