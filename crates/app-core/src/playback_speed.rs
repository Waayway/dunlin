/// How fast playback runs, as a multiple of the recording's own tempo: `1.0` is the
/// normal speed, `0.5` half, `2.0` double. Pitch follows the speed (this is a resampling
/// change, not a time stretch), which is what makes it cheap enough to run on every
/// buffer and what makes a sped-up track sound a semitone-and-then-some higher.
///
/// Stored as a count of 0.05 steps rather than an `f32` so that every value the UI can
/// reach is exact: stepping up from 1.0 twenty times lands on 2.0 and not on
/// 1.9999998, and two speeds compare equal when they look equal. Deliberately **not**
/// persisted — see `PlayerState::speed` — so unlike [`crate::CrossfadeSecs`] it carries no
/// `serde` derive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlaybackSpeed(u8);

impl PlaybackSpeed {
    /// The step the control moves in, as a count of hundredths — 0.05.
    const STEP_HUNDREDTHS: u16 = 5;

    /// `0.5`: the slowest the engine offers. Below this the resampler's filter would be
    /// doing more harm than the feature is worth, and speech is unintelligible anyway.
    pub const MIN: Self = Self(10);

    /// `1.0`: normal speed, and what every launch starts at.
    pub const NORMAL: Self = Self(20);

    /// `2.0`: the fastest the engine offers.
    pub const MAX: Self = Self(40);

    /// The speeds the player-bar menu offers as one-click presets. Not the whole range —
    /// the −/+ pair walks that in 0.05 steps.
    pub const PRESETS: [Self; 6] = [Self(10), Self(15), Self(20), Self(25), Self(30), Self(40)];

    /// Rounds to the nearest 0.05 step and clamps into `0.5..=2.0`, so no out-of-range or
    /// off-grid value can reach the engine however it arrived (an MPRIS client's `Rate`
    /// set, say, which is a plain float on the wire).
    pub fn from_f32(speed: f32) -> Self {
        if !speed.is_finite() {
            return Self::NORMAL;
        }
        let hundredths = (speed * 100.0).round();
        let steps = (hundredths / f32::from(Self::STEP_HUNDREDTHS)).round();
        let clamped = steps.clamp(f32::from(Self::MIN.0), f32::from(Self::MAX.0));
        Self(clamped as u8)
    }

    /// The multiplier the engine and the clock arithmetic use.
    pub fn as_f32(self) -> f32 {
        f32::from(self.0) * f32::from(Self::STEP_HUNDREDTHS) / 100.0
    }

    pub fn as_f64(self) -> f64 {
        f64::from(self.0) * f64::from(Self::STEP_HUNDREDTHS) / 100.0
    }

    pub fn is_normal(self) -> bool {
        self == Self::NORMAL
    }

    /// One press of the control's −/+ pair, clamped at both ends.
    pub fn stepped(self, steps: i16) -> Self {
        let moved = i16::from(self.0) + steps;
        Self(moved.clamp(i16::from(Self::MIN.0), i16::from(Self::MAX.0)) as u8)
    }

    /// The readout, e.g. `1x`, `1.25x`, `0.5x` — trailing zeroes trimmed, so the common
    /// speeds read as short as they sound.
    pub fn label(self) -> String {
        let text = format!("{:.2}", self.as_f32());
        let trimmed = text.trim_end_matches('0').trim_end_matches('.');
        format!("{trimmed}x")
    }
}

impl Default for PlaybackSpeed {
    fn default() -> Self {
        Self::NORMAL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_normal_speed() {
        assert_eq!(PlaybackSpeed::default(), PlaybackSpeed::NORMAL);
        assert!(PlaybackSpeed::default().is_normal());
        assert_eq!(PlaybackSpeed::NORMAL.as_f32(), 1.0);
        assert_eq!(PlaybackSpeed::NORMAL.label(), "1x");
    }

    #[test]
    fn the_range_runs_from_half_to_double() {
        assert_eq!(PlaybackSpeed::MIN.as_f32(), 0.5);
        assert_eq!(PlaybackSpeed::MAX.as_f32(), 2.0);
    }

    /// Every step the −/+ pair can reach is an exact multiple of 0.05, and walking the
    /// whole range hits 31 of them.
    #[test]
    fn stepping_walks_the_whole_range_in_exact_twentieths() {
        let mut speed = PlaybackSpeed::MIN;
        let mut seen = vec![speed];
        while speed != PlaybackSpeed::MAX {
            speed = speed.stepped(1);
            seen.push(speed);
        }
        assert_eq!(seen.len(), 31, "0.5 to 2.0 in 0.05 steps");
        for (index, speed) in seen.iter().enumerate() {
            let expected = 0.5 + 0.05 * index as f32;
            assert!(
                (speed.as_f32() - expected).abs() < 1e-6,
                "step {index}: {} vs {expected}",
                speed.as_f32()
            );
        }
        assert!(seen.contains(&PlaybackSpeed::NORMAL));
    }

    #[test]
    fn stepping_stops_at_both_ends() {
        assert_eq!(PlaybackSpeed::MIN.stepped(-1), PlaybackSpeed::MIN);
        assert_eq!(PlaybackSpeed::MIN.stepped(-100), PlaybackSpeed::MIN);
        assert_eq!(PlaybackSpeed::MAX.stepped(1), PlaybackSpeed::MAX);
        assert_eq!(PlaybackSpeed::MAX.stepped(100), PlaybackSpeed::MAX);
        assert_eq!(PlaybackSpeed::NORMAL.stepped(-1).as_f32(), 0.95);
        assert_eq!(PlaybackSpeed::NORMAL.stepped(1).as_f32(), 1.05);
    }

    #[test]
    fn a_float_from_outside_is_rounded_onto_the_grid_and_clamped() {
        assert_eq!(PlaybackSpeed::from_f32(1.0), PlaybackSpeed::NORMAL);
        assert_eq!(PlaybackSpeed::from_f32(1.26).as_f32(), 1.25);
        assert_eq!(PlaybackSpeed::from_f32(1.23).as_f32(), 1.25);
        assert_eq!(PlaybackSpeed::from_f32(1.22).as_f32(), 1.2);
        assert_eq!(PlaybackSpeed::from_f32(0.1), PlaybackSpeed::MIN);
        assert_eq!(PlaybackSpeed::from_f32(9.0), PlaybackSpeed::MAX);
        assert_eq!(PlaybackSpeed::from_f32(-1.0), PlaybackSpeed::MIN);
        // An MPRIS client is free to send anything at all; nothing may panic or divide
        // by zero downstream.
        assert_eq!(PlaybackSpeed::from_f32(f32::NAN), PlaybackSpeed::NORMAL);
        assert_eq!(
            PlaybackSpeed::from_f32(f32::INFINITY),
            PlaybackSpeed::NORMAL
        );
        assert_eq!(PlaybackSpeed::from_f32(0.0), PlaybackSpeed::MIN);
    }

    #[test]
    fn the_label_trims_the_zeroes_nobody_reads() {
        assert_eq!(PlaybackSpeed::MIN.label(), "0.5x");
        assert_eq!(PlaybackSpeed::from_f32(0.75).label(), "0.75x");
        assert_eq!(PlaybackSpeed::from_f32(1.5).label(), "1.5x");
        assert_eq!(PlaybackSpeed::MAX.label(), "2x");
    }

    #[test]
    fn every_preset_is_inside_the_range_and_in_order() {
        let presets = PlaybackSpeed::PRESETS;
        for window in presets.windows(2) {
            assert!(window[0] < window[1], "presets must be sorted");
        }
        for preset in presets {
            assert!(preset >= PlaybackSpeed::MIN && preset <= PlaybackSpeed::MAX);
            assert_eq!(PlaybackSpeed::from_f32(preset.as_f32()), preset);
        }
        assert!(presets.contains(&PlaybackSpeed::NORMAL));
    }

    /// The two accessors agree to within `f32`'s own precision — the `f64` one exists for
    /// the duration arithmetic (`Duration::mul_f64`), not to be more accurate about a
    /// value that came off a 0.05 grid.
    #[test]
    fn the_two_float_accessors_agree() {
        let mut speed = PlaybackSpeed::MIN;
        while speed != PlaybackSpeed::MAX {
            assert!(
                (speed.as_f64() - f64::from(speed.as_f32())).abs() < 1e-6,
                "{}",
                speed.label()
            );
            speed = speed.stepped(1);
        }
    }
}
