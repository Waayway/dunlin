use crate::{Listen, PlayContext, Quality, TrackDuration, TrackId};

/// Pure policy deciding whether a listen qualifies to be reported, and building the
/// `Listen` to send when it does. A listen counts once at least `min(30s, 50% of the
/// track's duration)` of *actually played* time has been credited — the lower of the two,
/// so a short track does not need a full 30 real seconds. Callers (`playback::EnginePlayer`)
/// only call `credit_playback` for time genuinely spent `Playing`: paused time is never
/// credited, and a seek's jump is never credited either, so neither fakes progress toward
/// the threshold. At most one report is ever produced per tracker.
#[derive(Debug, Clone, PartialEq)]
pub struct ListenTracker {
    track: TrackId,
    context: PlayContext,
    quality: Quality,
    threshold: TrackDuration,
    played: TrackDuration,
    reported: bool,
    start_timestamp_ms: u64,
}

impl ListenTracker {
    pub fn start(
        track: TrackId,
        context: PlayContext,
        quality: Quality,
        duration: TrackDuration,
        start_timestamp_ms: u64,
    ) -> Self {
        let half = TrackDuration::from_secs(duration.as_secs() / 2);
        let cap = TrackDuration::from_secs(30);
        let threshold = if half < cap { half } else { cap };
        Self {
            track,
            context,
            quality,
            threshold,
            played: TrackDuration::ZERO,
            reported: false,
            start_timestamp_ms,
        }
    }

    /// Credits actually-played time: call only for time spent `Playing`, never for a
    /// seek's jump or time spent paused.
    pub fn credit_playback(&mut self, played: TrackDuration) {
        self.played = TrackDuration::from_secs(self.played.as_secs() + played.as_secs());
    }

    pub fn has_crossed_threshold(&self) -> bool {
        self.played >= self.threshold
    }

    /// What the queue this listen belongs to was started from.
    pub fn context(&self) -> PlayContext {
        self.context.clone()
    }

    /// Call when the track ends or the queue moves away from it. Reports at most once:
    /// returns `Some` only the first time the threshold has been crossed by this call,
    /// `None` otherwise (including on every call after the first qualifying one).
    pub fn finish(&mut self, end_timestamp_ms: u64, end_position: TrackDuration) -> Option<Listen> {
        if self.reported || !self.has_crossed_threshold() {
            self.reported = true;
            return None;
        }
        self.reported = true;
        Some(Listen {
            track: self.track.clone(),
            quality: self.quality,
            context: self.context.clone(),
            start_timestamp_ms: self.start_timestamp_ms,
            end_timestamp_ms,
            start_position: TrackDuration::ZERO,
            end_position,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracker(duration_secs: u64) -> ListenTracker {
        ListenTracker::start(
            TrackId::new("t1"),
            PlayContext::Album(crate::AlbumId::new("al1")),
            Quality::Lossless,
            TrackDuration::from_secs(duration_secs),
            1_000,
        )
    }

    #[test]
    fn threshold_is_30s_for_a_long_track() {
        let t = tracker(300);
        assert!(!t.has_crossed_threshold());
        let mut t = t;
        t.credit_playback(TrackDuration::from_secs(29));
        assert!(!t.has_crossed_threshold());
        t.credit_playback(TrackDuration::from_secs(1));
        assert!(t.has_crossed_threshold());
    }

    #[test]
    fn threshold_is_half_duration_for_a_short_track() {
        let mut t = tracker(40); // half = 20s, less than the 30s cap
        t.credit_playback(TrackDuration::from_secs(19));
        assert!(!t.has_crossed_threshold());
        t.credit_playback(TrackDuration::from_secs(1));
        assert!(t.has_crossed_threshold());
    }

    #[test]
    fn finish_before_the_threshold_reports_nothing() {
        let mut t = tracker(300);
        t.credit_playback(TrackDuration::from_secs(10));
        assert_eq!(t.finish(2_000, TrackDuration::from_secs(10)), None);
    }

    #[test]
    fn finish_past_the_threshold_reports_the_listen() {
        let mut t = tracker(300);
        t.credit_playback(TrackDuration::from_secs(30));
        let listen = t
            .finish(5_000, TrackDuration::from_secs(45))
            .expect("threshold was crossed");
        assert_eq!(listen.track, TrackId::new("t1"));
        assert_eq!(listen.quality, Quality::Lossless);
        assert_eq!(
            listen.context,
            PlayContext::Album(crate::AlbumId::new("al1"))
        );
        assert_eq!(listen.start_timestamp_ms, 1_000);
        assert_eq!(listen.end_timestamp_ms, 5_000);
        assert_eq!(listen.start_position, TrackDuration::ZERO);
        assert_eq!(listen.end_position, TrackDuration::from_secs(45));
    }

    #[test]
    fn finish_only_reports_once() {
        let mut t = tracker(60);
        t.credit_playback(TrackDuration::from_secs(30));
        assert!(t.finish(1_500, TrackDuration::from_secs(30)).is_some());
        assert_eq!(t.finish(9_999, TrackDuration::from_secs(60)), None);
    }

    #[test]
    fn uncredited_time_never_counts_towards_the_threshold() {
        // A caller that never calls `credit_playback` (e.g. the track stayed paused, or
        // every position update was a seek) never crosses the threshold, no matter how
        // much wall-clock time passed.
        let mut t = tracker(60);
        assert_eq!(t.finish(999_999, TrackDuration::from_secs(1)), None);
    }
}
