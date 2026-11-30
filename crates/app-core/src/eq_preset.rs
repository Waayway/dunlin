use serde::{Deserialize, Serialize};

use crate::eq_band_gains::EqBandGains;

/// The named equalizer curves the settings page offers, plus `Custom` for the curve the
/// user drew themselves.
///
/// The six named curves are taste, not science: they are the shapes a tone control is
/// usually asked for, kept inside ±6 dB so the automatic headroom never has to turn a
/// track down by more than that. `Custom` is not a curve of its own — it means "use the
/// gains stored next to the preset", which is why picking a named preset and coming back
/// to `Custom` finds the drawn curve still there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EqPreset {
    /// Every band at 0 dB: the equalizer is bypassed, bit for bit. What a fresh install
    /// plays.
    #[default]
    Flat,
    Bass,
    Vocal,
    Acoustic,
    Rock,
    Classical,
    /// The gains stored in the settings file, drawn band by band.
    Custom,
}

impl EqPreset {
    /// The order the settings page shows them in: Flat first (it is the default and the
    /// way back to bypass), Custom last (it is where editing a band lands).
    pub const ALL: [Self; 7] = [
        Self::Flat,
        Self::Bass,
        Self::Vocal,
        Self::Acoustic,
        Self::Rock,
        Self::Classical,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Flat => "Flat",
            Self::Bass => "Bass",
            Self::Vocal => "Vocal",
            Self::Acoustic => "Acoustic",
            Self::Rock => "Rock",
            Self::Classical => "Classical",
            Self::Custom => "Custom",
        }
    }

    /// This preset's curve, or `None` for [`EqPreset::Custom`], which has no curve of its
    /// own — see [`crate::EqualizerSettings::bands`], which is what resolves that.
    ///
    /// Bands in order: 31.5, 63, 125, 250, 500 Hz, 1, 2, 4, 8, 16 kHz.
    pub fn gains(self) -> Option<EqBandGains> {
        let gains = match self {
            Self::Flat => return Some(EqBandGains::FLAT),
            // A low shelf in all but name, tapering out by 500 Hz so it adds weight
            // without making a voice boomy.
            Self::Bass => [6, 5, 3, 1, 0, 0, 0, 0, 0, 0],
            // Presence: the 1-4 kHz range a voice sits in, with the rumble below and the
            // air above pulled back out of its way.
            Self::Vocal => [-3, -2, -1, 1, 3, 4, 3, 1, -1, -2],
            // Gentle smile for unamplified instruments: body and string detail, mids left
            // alone.
            Self::Acoustic => [4, 3, 1, 0, 1, 1, 2, 3, 2, 1],
            // The usual V: slam at the bottom, bite at the top, the muddy 250 Hz dipped.
            Self::Rock => [5, 4, 1, -2, -2, -1, 2, 4, 5, 4],
            // Hall sound: weight and air, with the forward upper mids of a close mic
            // taken down a little.
            Self::Classical => [4, 3, 2, 0, -1, -1, 0, 2, 3, 4],
            Self::Custom => return None,
        };
        Some(EqBandGains::new(gains))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_flat_and_bypasses_the_equalizer() {
        assert_eq!(EqPreset::default(), EqPreset::Flat);
        assert_eq!(EqPreset::Flat.gains(), Some(EqBandGains::FLAT));
        assert!(EqPreset::Flat.gains().is_some_and(|gains| gains.is_flat()));
    }

    #[test]
    fn every_preset_is_offered_with_a_label_and_a_curve_except_custom() {
        assert_eq!(EqPreset::ALL.len(), 7);
        for preset in EqPreset::ALL {
            assert!(!preset.label().is_empty(), "{preset:?} has no label");
            match preset {
                EqPreset::Custom => assert_eq!(preset.gains(), None),
                _ => assert!(preset.gains().is_some(), "{preset:?} has no curve"),
            }
        }
    }

    /// A named curve that asks for more than ±6 dB would make the headroom stage turn the
    /// whole track down by more than it boosted one octave, which is not what picking
    /// "Rock" is meant to do.
    #[test]
    fn no_named_curve_asks_for_more_than_six_db_of_boost() {
        for preset in EqPreset::ALL {
            let Some(gains) = preset.gains() else {
                continue;
            };
            for index in 0..crate::EQ_BAND_COUNT {
                assert!(
                    gains.gain_db(index).abs() <= 6.0,
                    "{preset:?} band {index} is {} dB",
                    gains.gain_db(index)
                );
            }
        }
    }

    #[test]
    fn only_flat_is_a_flat_curve() {
        for preset in EqPreset::ALL {
            let Some(gains) = preset.gains() else {
                continue;
            };
            assert_eq!(
                gains.is_flat(),
                preset == EqPreset::Flat,
                "{preset:?} is the wrong kind of curve"
            );
        }
    }

    #[test]
    fn the_preset_round_trips_through_json_in_snake_case() {
        let text = serde_json::to_string(&EqPreset::Classical).unwrap();
        assert_eq!(text, "\"classical\"");
        assert_eq!(
            serde_json::from_str::<EqPreset>(&text).unwrap(),
            EqPreset::Classical
        );
    }
}
