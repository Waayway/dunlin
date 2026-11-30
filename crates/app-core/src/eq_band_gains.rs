use serde::{Deserialize, Serialize};

use crate::eq_bands::EQ_BAND_COUNT;

/// The ten band gains of an equalizer curve, in whole dB.
///
/// Whole numbers rather than `f32`, for the reason [`crate::LoudnessTarget`] and
/// [`crate::CrossfadeSecs`] are: it is what the settings page offers (a −/+ pair per band)
/// and what the file stores, and a third of a dB on one octave is not something anyone
/// sets deliberately. Stored as a bare JSON array of ten numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EqBandGains([i8; EQ_BAND_COUNT]);

impl EqBandGains {
    /// Every band at 0 dB: the equalizer is bypassed entirely, bit for bit.
    pub const FLAT: Self = Self([0; EQ_BAND_COUNT]);

    /// How far one band may be moved. ±12 dB is as much as a tone control is worth: more
    /// than that and the automatic headroom (see `audio_engine::equalizer`) turns the
    /// whole track down further than the band is turned up.
    pub const MIN_DB: i8 = -12;
    pub const MAX_DB: i8 = 12;

    /// Clamps every band into `MIN_DB..=MAX_DB`, so no out-of-range gain can reach the
    /// engine.
    pub fn new(gains: [i8; EQ_BAND_COUNT]) -> Self {
        Self(gains.map(|gain| gain.clamp(Self::MIN_DB, Self::MAX_DB)))
    }

    /// The same value with the range re-applied — for a curve that arrived as data rather
    /// than through [`EqBandGains::new`] (a hand-edited settings file deserialises
    /// straight into the inner array, which `Settings::sanitized` passes through here).
    pub fn clamped(self) -> Self {
        Self::new(self.0)
    }

    /// Band `index`'s gain in dB, 0 for an index this layout does not have.
    pub fn gain_db(&self, index: usize) -> f32 {
        self.0.get(index).copied().unwrap_or(0) as f32
    }

    /// The ten gains in band order, for the engine's curve and for the settings page.
    pub fn as_array(&self) -> [i8; EQ_BAND_COUNT] {
        self.0
    }

    /// Whether this curve does nothing at all. The one case the engine is required to
    /// leave the samples untouched.
    pub fn is_flat(&self) -> bool {
        self.0.iter().all(|gain| *gain == 0)
    }

    /// One click of band `index`'s −/+ pair, clamped at both ends. An index this layout
    /// does not have leaves the curve alone.
    pub fn stepped(mut self, index: usize, delta: i16) -> Self {
        if let Some(gain) = self.0.get_mut(index) {
            *gain = (*gain as i16 + delta).clamp(Self::MIN_DB as i16, Self::MAX_DB as i16) as i8;
        }
        self
    }

    /// Band `index`'s value readout: "+6 dB", "0 dB", "-3 dB".
    pub fn label(&self, index: usize) -> String {
        let gain = self.0.get(index).copied().unwrap_or(0);
        if gain == 0 {
            "0 dB".to_string()
        } else {
            format!("{gain:+} dB")
        }
    }
}

impl Default for EqBandGains {
    fn default() -> Self {
        Self::FLAT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_flat() {
        assert_eq!(EqBandGains::default(), EqBandGains::FLAT);
        assert!(EqBandGains::default().is_flat());
        assert_eq!(EqBandGains::default().label(0), "0 dB");
    }

    #[test]
    fn a_gain_out_of_range_is_clamped_however_it_arrives() {
        let built = EqBandGains::new([99, -99, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(built.gain_db(0), EqBandGains::MAX_DB as f32);
        assert_eq!(built.gain_db(1), EqBandGains::MIN_DB as f32);
        let hand_edited: EqBandGains =
            serde_json::from_str("[120, 0, 0, 0, 0, 0, 0, 0, 0, -120]").unwrap();
        assert_eq!(hand_edited.clamped().gain_db(0), EqBandGains::MAX_DB as f32);
        assert_eq!(hand_edited.clamped().gain_db(9), EqBandGains::MIN_DB as f32);
    }

    #[test]
    fn stepping_moves_one_band_and_stops_at_both_ends() {
        let one_up = EqBandGains::FLAT.stepped(5, 1);
        assert_eq!(one_up.gain_db(5), 1.0);
        assert_eq!(
            one_up.gain_db(4),
            0.0,
            "its neighbours stay where they were"
        );
        assert!(!one_up.is_flat());

        let mut loud = EqBandGains::FLAT;
        for _ in 0..40 {
            loud = loud.stepped(0, 1);
        }
        assert_eq!(loud.gain_db(0), EqBandGains::MAX_DB as f32);
        let mut quiet = EqBandGains::FLAT;
        for _ in 0..40 {
            quiet = quiet.stepped(0, -1);
        }
        assert_eq!(quiet.gain_db(0), EqBandGains::MIN_DB as f32);

        assert!(
            EqBandGains::FLAT.stepped(99, 1).is_flat(),
            "an impossible index must not panic or change the curve"
        );
    }

    #[test]
    fn the_curve_round_trips_as_a_bare_array() {
        let gains = EqBandGains::new([6, 5, 3, 1, 0, 0, 0, 0, -2, -3]);
        let text = serde_json::to_string(&gains).unwrap();
        assert_eq!(text, "[6,5,3,1,0,0,0,0,-2,-3]");
        assert_eq!(serde_json::from_str::<EqBandGains>(&text).unwrap(), gains);
    }

    #[test]
    fn the_labels_read_as_a_tone_control() {
        let gains = EqBandGains::new([6, 0, -3, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(gains.label(0), "+6 dB");
        assert_eq!(gains.label(1), "0 dB");
        assert_eq!(gains.label(2), "-3 dB");
    }
}
