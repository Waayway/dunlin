use std::time::Duration;

/// How soon before the end of a track the engine's `QueueNext` should be sent, so the
/// resolve + decode-open has time to finish before the current track actually ends.
const REMAINING_THRESHOLD: Duration = Duration::from_secs(10);

/// Fraction of the track elapsed at which to prefetch — the rule that actually ends up
/// deciding it for tracks longer than `REMAINING_THRESHOLD / (1.0 - ELAPSED_FRACTION)`
/// (around 33s): below that, "10 seconds left" is always reached first.
const ELAPSED_FRACTION: f64 = 0.7;

/// Whether now is the moment to resolve and `QueueNext` the next track: about 10 seconds
/// left, or 70 percent elapsed, whichever comes first.
pub(crate) fn should_prefetch(position: Duration, duration: Duration) -> bool {
    if duration.is_zero() {
        return false;
    }
    let remaining = duration.saturating_sub(position);
    if remaining <= REMAINING_THRESHOLD {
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
            Duration::from_secs(300)
        ));
    }

    #[test]
    fn prefetches_when_ten_seconds_remain_in_a_long_track() {
        assert!(should_prefetch(
            Duration::from_secs(291),
            Duration::from_secs(300)
        ));
    }

    #[test]
    fn the_ten_second_floor_wins_the_race_on_a_short_track() {
        // 20s track: "10s left" is position 10s, "70% elapsed" is position 14s — the
        // earlier (10s-remaining) rule is the one that actually fires here.
        assert!(!should_prefetch(
            Duration::from_secs(9),
            Duration::from_secs(20)
        ));
        assert!(should_prefetch(
            Duration::from_secs(10),
            Duration::from_secs(20)
        ));
    }

    #[test]
    fn the_elapsed_fraction_wins_the_race_on_a_medium_track() {
        // 40s track: "70% elapsed" is position 28s, "10s left" is position 30s — the
        // earlier (elapsed-fraction) rule is the one that actually fires here.
        assert!(!should_prefetch(
            Duration::from_secs(27),
            Duration::from_secs(40)
        ));
        assert!(should_prefetch(
            Duration::from_secs(28),
            Duration::from_secs(40)
        ));
    }

    #[test]
    fn a_zero_duration_track_never_triggers_a_prefetch() {
        assert!(!should_prefetch(Duration::ZERO, Duration::ZERO));
    }

    #[test]
    fn position_past_the_end_still_prefetches_rather_than_panicking() {
        assert!(should_prefetch(
            Duration::from_secs(400),
            Duration::from_secs(300)
        ));
    }
}
