//! The playback-speed range the engine honours, and the clamp that enforces it.
//!
//! Restated here rather than shared with `app_core::PlaybackSpeed` (which is the same
//! range, on a 0.05 grid) for the same reason `engine::crossfade::MAX_CROSSFADE` is: this
//! crate stays free of a dependency on `app-core`, and the engine's commands take plain
//! numbers that any caller could overshoot.

/// Half speed, an octave down.
pub const MIN_SPEED: f32 = 0.5;

/// Double speed, an octave up.
pub const MAX_SPEED: f32 = 2.0;

/// Normal speed: the recording's own tempo and pitch, and the engine's default.
pub const NORMAL_SPEED: f32 = 1.0;

/// Clamps into `MIN_SPEED..=MAX_SPEED`, mapping a NaN onto normal speed — so no caller
/// can turn the resampler's ratio into a zero, a negative or a NaN.
pub fn clamp_speed(speed: f32) -> f32 {
    if speed.is_nan() {
        return NORMAL_SPEED;
    }
    speed.clamp(MIN_SPEED, MAX_SPEED)
}

/// Whether this speed is the normal one, i.e. whether the speed stage can be skipped
/// entirely (which is what keeps a 1.0 engine bit-identical to one with no speed control
/// at all).
pub fn is_normal_speed(speed: f32) -> bool {
    (speed - NORMAL_SPEED).abs() < f32::EPSILON
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_range_is_clamped_at_both_ends() {
        assert_eq!(clamp_speed(0.1), MIN_SPEED);
        assert_eq!(clamp_speed(0.0), MIN_SPEED);
        assert_eq!(clamp_speed(-4.0), MIN_SPEED);
        assert_eq!(clamp_speed(9.0), MAX_SPEED);
        assert_eq!(clamp_speed(1.25), 1.25);
    }

    #[test]
    fn a_nan_becomes_normal_speed_rather_than_a_nan_ratio() {
        assert_eq!(clamp_speed(f32::NAN), NORMAL_SPEED);
        assert_eq!(clamp_speed(f32::INFINITY), MAX_SPEED);
        assert_eq!(clamp_speed(f32::NEG_INFINITY), MIN_SPEED);
    }

    #[test]
    fn only_one_is_the_normal_speed() {
        assert!(is_normal_speed(NORMAL_SPEED));
        assert!(!is_normal_speed(MIN_SPEED));
        assert!(!is_normal_speed(1.05));
    }
}
