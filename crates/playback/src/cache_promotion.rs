use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use app_core::TrackDuration;

/// Tracks whether the current track has been played enough — to the end, or at least
/// half of it — to flip the shared flag a `SpoolSource` checks before it would
/// otherwise delete its finished download (D17/phase 22b's promotion rule). Shaped like
/// `app_core::ListenTracker`, but with its own, deliberately simpler threshold: a flat
/// half, not `ListenTracker`'s `min(30s, half)` scrobble minimum — caching a whole
/// multi-minute track after 30 seconds of listening would be a much larger bet on "this
/// one keeps playing" than reporting a listen is.
///
/// Credited the same way `ListenTracker` is: only time a caller has actually observed as
/// `Playing` and moving forward, never a seek's jump and never paused time — see
/// `events::credit_listen_time`, which drives both trackers from the one position tick.
pub(crate) struct CachePromotion {
    threshold: TrackDuration,
    played: TrackDuration,
    should_keep: Arc<AtomicBool>,
}

impl CachePromotion {
    pub(crate) fn start(duration: TrackDuration, should_keep: Arc<AtomicBool>) -> Self {
        Self {
            threshold: TrackDuration::from_secs(duration.as_secs() / 2),
            played: TrackDuration::ZERO,
            should_keep,
        }
    }

    pub(crate) fn credit_playback(&mut self, played: TrackDuration) {
        self.played = TrackDuration::from_secs(self.played.as_secs() + played.as_secs());
        if self.played >= self.threshold {
            self.should_keep.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flag() -> Arc<AtomicBool> {
        Arc::new(AtomicBool::new(false))
    }

    #[test]
    fn half_of_a_long_track_flips_the_flag() {
        let keep = flag();
        let mut tracker = CachePromotion::start(TrackDuration::from_secs(300), Arc::clone(&keep));
        tracker.credit_playback(TrackDuration::from_secs(149));
        assert!(!keep.load(Ordering::Relaxed));
        tracker.credit_playback(TrackDuration::from_secs(1));
        assert!(keep.load(Ordering::Relaxed));
    }

    #[test]
    fn a_short_track_still_needs_half_not_a_fixed_minimum() {
        let keep = flag();
        let mut tracker = CachePromotion::start(TrackDuration::from_secs(20), Arc::clone(&keep));
        tracker.credit_playback(TrackDuration::from_secs(9));
        assert!(!keep.load(Ordering::Relaxed));
        tracker.credit_playback(TrackDuration::from_secs(1));
        assert!(keep.load(Ordering::Relaxed));
    }

    #[test]
    fn playing_all_the_way_through_crosses_the_half_threshold_along_the_way() {
        let keep = flag();
        let mut tracker = CachePromotion::start(TrackDuration::from_secs(10), Arc::clone(&keep));
        for _ in 0..10 {
            tracker.credit_playback(TrackDuration::from_secs(1));
        }
        assert!(keep.load(Ordering::Relaxed));
    }

    #[test]
    fn skipping_well_before_halfway_never_flips_the_flag() {
        let keep = flag();
        let mut tracker = CachePromotion::start(TrackDuration::from_secs(300), Arc::clone(&keep));
        tracker.credit_playback(TrackDuration::from_secs(20));
        assert!(!keep.load(Ordering::Relaxed));
    }
}
