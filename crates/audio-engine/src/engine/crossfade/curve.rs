/// The outgoing and incoming gains at `progress` (0 = the start of the overlap, 1 = its
/// end), as an **equal-power** pair: `out² + in² == 1` at every point, so two unrelated
/// tracks keep a constant total power across the overlap instead of dipping in the middle
/// the way a straight-line (equal-amplitude) crossfade does.
///
/// `cos`/`sin` of a quarter turn is the standard shape for that; `progress` is clamped, so
/// a caller that overruns the overlap by part of a buffer gets `(0, 1)` rather than a sign
/// flip.
pub(super) fn equal_power_gains(progress: f32) -> (f32, f32) {
    // `f32::clamp` passes a NaN straight through, which would silence the output for the
    // rest of the overlap; the mixer's own progress is always finite, so this only guards
    // the type, not a case that happens.
    let progress = if progress.is_nan() {
        0.0
    } else {
        progress.clamp(0.0, 1.0)
    };
    let angle = progress * std::f32::consts::FRAC_PI_2;
    (angle.cos(), angle.sin())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ends_are_one_track_each() {
        let (out, incoming) = equal_power_gains(0.0);
        assert!((out - 1.0).abs() < 1e-6, "{out}");
        assert!(incoming.abs() < 1e-6, "{incoming}");

        let (out, incoming) = equal_power_gains(1.0);
        assert!(out.abs() < 1e-6, "{out}");
        assert!((incoming - 1.0).abs() < 1e-6, "{incoming}");
    }

    #[test]
    fn the_power_sum_is_one_all_the_way_across() {
        for step in 0..=1_000 {
            let progress = step as f32 / 1_000.0;
            let (out, incoming) = equal_power_gains(progress);
            let power = out * out + incoming * incoming;
            assert!((power - 1.0).abs() < 1e-5, "power {power} at {progress}");
        }
    }

    #[test]
    fn the_middle_is_minus_three_decibels_on_both_sides() {
        let (out, incoming) = equal_power_gains(0.5);
        let half_power = std::f32::consts::FRAC_1_SQRT_2;
        assert!((out - half_power).abs() < 1e-6, "{out}");
        assert!((incoming - half_power).abs() < 1e-6, "{incoming}");
    }

    #[test]
    fn each_side_moves_in_one_direction_only() {
        let mut previous = equal_power_gains(0.0);
        for step in 1..=200 {
            let gains = equal_power_gains(step as f32 / 200.0);
            assert!(
                gains.0 <= previous.0,
                "the outgoing track must only fade down"
            );
            assert!(
                gains.1 >= previous.1,
                "the incoming track must only fade up"
            );
            previous = gains;
        }
    }

    #[test]
    fn progress_outside_the_overlap_is_clamped() {
        assert_eq!(equal_power_gains(-5.0), equal_power_gains(0.0));
        assert_eq!(equal_power_gains(7.5), equal_power_gains(1.0));
        assert_eq!(equal_power_gains(f32::NAN), equal_power_gains(0.0));
    }
}
