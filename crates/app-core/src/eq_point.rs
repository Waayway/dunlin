use serde::{Deserialize, Serialize};

pub use eq_design::BandKind;

/// One point on the graphic equalizer: where it sits, how far it moves the signal, how
/// wide, and whether it is in effect.
///
/// `audio_engine::EqBand` is the engine's own, deliberately separate copy of this shape
/// (see `playback::equalizer_curve`): this one is what the settings page edits and the
/// file stores, that one is what a filter needs. The ranges here are the settings
/// page's and the file's; the engine takes whatever it is handed and designs what it
/// can (`eq_design::design`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EqPoint {
    pub kind: BandKind,
    pub frequency_hz: f32,
    pub gain_db: f32,
    /// For [`BandKind::Peak`] the usual bandwidth ratio; for the shelves the cookbook's
    /// shelf slope; for the low/high-pass kinds the corner's resonance. See
    /// `eq_design::design` for what each kind reads it as.
    pub q: f32,
    pub enabled: bool,
}

impl EqPoint {
    pub const MIN_FREQUENCY_HZ: f32 = 20.0;
    pub const MAX_FREQUENCY_HZ: f32 = 20_000.0;
    pub const MIN_GAIN_DB: f32 = -15.0;
    pub const MAX_GAIN_DB: f32 = 15.0;
    pub const MIN_Q: f32 = 0.1;
    pub const MAX_Q: f32 = 10.0;

    pub fn new(kind: BandKind, frequency_hz: f32, gain_db: f32, q: f32, enabled: bool) -> Self {
        Self {
            kind,
            frequency_hz,
            gain_db,
            q,
            enabled,
        }
        .clamped()
    }

    /// Re-applies every field's own range, for a point that arrived as data rather than
    /// through [`EqPoint::new`] (a hand-edited settings file deserialises straight into
    /// this struct). A non-finite number lands on this field's own neutral default
    /// rather than on one of the range's ends, since neither end is "closer" to a NaN.
    pub fn clamped(self) -> Self {
        Self {
            kind: self.kind,
            frequency_hz: clamp_or(
                self.frequency_hz,
                Self::MIN_FREQUENCY_HZ,
                Self::MAX_FREQUENCY_HZ,
                1_000.0,
            ),
            gain_db: clamp_or(self.gain_db, Self::MIN_GAIN_DB, Self::MAX_GAIN_DB, 0.0),
            q: clamp_or(self.q, Self::MIN_Q, Self::MAX_Q, 1.41),
            enabled: self.enabled,
        }
    }

    /// Whether this point would change the signal at all: disabled is flat on every
    /// kind, and a peak or shelf is also flat at a negligible gain. A low-pass or
    /// high-pass has no gain to be flat about, so an enabled one never is.
    pub fn is_flat(&self) -> bool {
        if !self.enabled {
            return true;
        }
        self.kind.uses_gain() && self.gain_db.abs() < 1e-4
    }
}

impl Default for EqPoint {
    fn default() -> Self {
        Self {
            kind: BandKind::Peak,
            frequency_hz: 1_000.0,
            gain_db: 0.0,
            q: 1.41,
            enabled: true,
        }
    }
}

fn clamp_or(value: f32, min: f32, max: f32, default: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        default
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_a_flat_peak_at_a_kilohertz() {
        assert!(EqPoint::default().is_flat());
        assert_eq!(EqPoint::default().kind, BandKind::Peak);
    }

    #[test]
    fn every_field_is_clamped_to_its_own_range() {
        let too_much = EqPoint::new(BandKind::Peak, 99_000.0, 99.0, 99.0, true);
        assert_eq!(too_much.frequency_hz, EqPoint::MAX_FREQUENCY_HZ);
        assert_eq!(too_much.gain_db, EqPoint::MAX_GAIN_DB);
        assert_eq!(too_much.q, EqPoint::MAX_Q);

        let too_little = EqPoint::new(BandKind::Peak, -5.0, -99.0, -5.0, true);
        assert_eq!(too_little.frequency_hz, EqPoint::MIN_FREQUENCY_HZ);
        assert_eq!(too_little.gain_db, EqPoint::MIN_GAIN_DB);
        assert_eq!(too_little.q, EqPoint::MIN_Q);
    }

    #[test]
    fn a_non_finite_field_lands_on_its_own_neutral_default_not_a_range_end() {
        let point = EqPoint::new(
            BandKind::Peak,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            true,
        );
        assert_eq!(point.frequency_hz, 1_000.0);
        assert_eq!(point.gain_db, 0.0);
        assert_eq!(point.q, 1.41);
    }

    #[test]
    fn a_low_pass_is_never_flat_while_enabled_whatever_its_gain() {
        let point = EqPoint::new(BandKind::LowPass, 8_000.0, 0.0, 0.707, true);
        assert!(!point.is_flat());
    }

    #[test]
    fn a_disabled_point_is_flat_whatever_its_kind() {
        let point = EqPoint::new(BandKind::LowPass, 8_000.0, 0.0, 0.707, false);
        assert!(point.is_flat());
    }
}
