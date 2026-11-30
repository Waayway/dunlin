use std::time::Duration;

use app_core::CrossfadeSecs;

/// How soon before the end of a track the engine's `QueueNext` should be sent, so the
/// resolve + decode-open has time to finish before the current track actually ends.
const REMAINING_THRESHOLD: Duration = Duration::from_secs(10);

/// Fraction of the track elapsed at which to prefetch — the rule that actually ends up
/// deciding it for tracks longer than `REMAINING_THRESHOLD / (1.0 - ELAPSED_FRACTION)`
/// (around 33s): below that, "10 seconds left" is always reached first.
const ELAPSED_FRACTION: f64 = 0.7;

/// How far ahead of the overlap itself the next track has to be queued, on top of the
/// crossfade length: the resolve is a network call and the engine only starts an overlap
/// with a track it already has open.
const CROSSFADE_LEAD: Duration = Duration::from_secs(5);

/// Whether now is the moment to resolve and `QueueNext` the next track: about 10 seconds
/// left, or 70 percent elapsed, whichever comes first — and never later than the crossfade
/// needs, since the engine can only fade into a track it has already been handed (a 12
/// second crossfade has to be queued with 17 seconds left, not 10).
pub(crate) fn should_prefetch(
    position: Duration,
    duration: Duration,
    crossfade: CrossfadeSecs,
) -> bool {
    if duration.is_zero() {
        return false;
    }
    let threshold = REMAINING_THRESHOLD.max(crossfade.as_duration() + CROSSFADE_LEAD);
    let remaining = duration.saturating_sub(position);
    if remaining <= threshold {
        return true;
    }
    position.as_secs_f64() >= duration.as_secs_f64() * ELAPSED_FRACTION
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn does_not_prefetch_early_in_a_long_track() {
        assert!(!should_prefetch(
            Duration::from_secs(10),
            Duration::from_secs(300),
            CrossfadeSecs::OFF
        ));
    }

    #[test]
    fn prefetches_when_ten_seconds_remain_in_a_long_track() {
        assert!(should_prefetch(
            Duration::from_secs(291),
            Duration::from_secs(300),
            CrossfadeSecs::OFF
        ));
    }

    #[test]
    fn the_ten_second_floor_wins_the_race_on_a_short_track() {
        // 20s track: "10s left" is position 10s, "70% elapsed" is position 14s — the
        // earlier (10s-remaining) rule is the one that actually fires here.
        assert!(!should_prefetch(
            Duration::from_secs(9),
            Duration::from_secs(20),
            CrossfadeSecs::OFF
        ));
        assert!(should_prefetch(
            Duration::from_secs(10),
            Duration::from_secs(20),
            CrossfadeSecs::OFF
        ));
    }

    #[test]
    fn the_elapsed_fraction_wins_the_race_on_a_medium_track() {
        // 40s track: "70% elapsed" is position 28s, "10s left" is position 30s — the
        // earlier (elapsed-fraction) rule is the one that actually fires here.
        assert!(!should_prefetch(
            Duration::from_secs(27),
            Duration::from_secs(40),
            CrossfadeSecs::OFF
        ));
        assert!(should_prefetch(
            Duration::from_secs(28),
            Duration::from_secs(40),
            CrossfadeSecs::OFF
        ));
    }

    #[test]
    fn a_zero_duration_track_never_triggers_a_prefetch() {
        assert!(!should_prefetch(
            Duration::ZERO,
            Duration::ZERO,
            CrossfadeSecs::OFF
        ));
    }

    #[test]
    fn position_past_the_end_still_prefetches_rather_than_panicking() {
        assert!(should_prefetch(
            Duration::from_secs(400),
            Duration::from_secs(300),
            CrossfadeSecs::OFF
        ));
    }

    /// The engine can only fade into a track it already holds, so a long crossfade has to
    /// move the prefetch earlier than the usual 10-second floor. A 50s track, where the
    /// floor (not the 70 % rule, which fires at 35s) is what decides it.
    #[test]
    fn a_long_crossfade_prefetches_before_the_overlap_starts() {
        let twelve = CrossfadeSecs::new(12);
        // 17 seconds left: the overlap is due in 5, and the resolve has that long.
        assert!(should_prefetch(
            Duration::from_secs(33),
            Duration::from_secs(50),
            twelve
        ));
        assert!(!should_prefetch(
            Duration::from_secs(32),
            Duration::from_secs(50),
            twelve
        ));
        // With crossfade off the same position is still too early, so this really is the
        // crossfade moving the prefetch rather than the 70 % rule firing anyway.
        assert!(!should_prefetch(
            Duration::from_secs(33),
            Duration::from_secs(50),
            CrossfadeSecs::OFF
        ));
    }

    /// A crossfade that fits inside the lead time the prefetch already had changes nothing.
    #[test]
    fn a_short_crossfade_keeps_the_ten_second_floor() {
        for secs in 0..=5 {
            let crossfade = CrossfadeSecs::new(secs);
            assert!(
                !should_prefetch(Duration::from_secs(9), Duration::from_secs(20), crossfade),
                "{secs} s"
            );
            assert!(
                should_prefetch(Duration::from_secs(10), Duration::from_secs(20), crossfade),
                "{secs} s"
            );
        }
    }
}
