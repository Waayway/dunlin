use serde::{Deserialize, Serialize};

use crate::eq_band_gains::EqBandGains;
use crate::eq_preset::EqPreset;

/// The whole equalizer as it is persisted and as the player is told about it: which preset
/// is chosen, plus the custom curve the user drew.
///
/// Both are kept at once on purpose. The custom curve survives a trip through Flat and
/// back, which is what makes "Flat" usable as an A/B switch rather than a way to lose the
/// curve you spent a minute on — and it means the file says what the user chose, not only
/// what it works out to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct EqualizerSettings {
    pub preset: EqPreset,
    /// The curve behind [`EqPreset::Custom`]. Edited by the settings page's per-band −/+
    /// pairs, ignored while a named preset is chosen.
    pub custom: EqBandGains,
}

impl EqualizerSettings {
    /// Flat, with a flat custom curve: what a fresh install plays, and the one state the
    /// engine is required to pass through bit for bit.
    pub const FLAT: Self = Self {
        preset: EqPreset::Flat,
        custom: EqBandGains::FLAT,
    };

    /// The gains actually in force: the preset's own curve, or the custom one.
    pub fn bands(&self) -> EqBandGains {
        self.preset.gains().unwrap_or(self.custom)
    }

    /// Whether the equalizer does nothing — a flat preset, or a custom curve that happens
    /// to be all zeros. The engine bypasses its filters entirely in this case.
    pub fn is_flat(&self) -> bool {
        self.bands().is_flat()
    }

    /// The same settings with every band's range re-applied, for a hand-edited file.
    pub fn clamped(self) -> Self {
        Self {
            preset: self.preset,
            custom: self.custom.clamped(),
        }
    }

    /// Moves one band of the *custom* curve by `delta` dB and selects it.
    ///
    /// Editing a band while a named preset is showing starts the custom curve from that
    /// preset rather than from whatever was stored before, so dragging 63 Hz up while
    /// "Rock" is on keeps the rest of Rock instead of jumping to an unrelated curve.
    pub fn stepped(self, index: usize, delta: i16) -> Self {
        Self {
            preset: EqPreset::Custom,
            custom: self.bands().stepped(index, delta),
        }
    }

    /// Picks a preset. The custom curve is kept as it is, so coming back to
    /// [`EqPreset::Custom`] finds it again.
    pub fn with_preset(self, preset: EqPreset) -> Self {
        Self { preset, ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_install_is_flat_and_bypassed() {
        assert_eq!(EqualizerSettings::default(), EqualizerSettings::FLAT);
        assert!(EqualizerSettings::default().is_flat());
        assert_eq!(EqualizerSettings::default().bands(), EqBandGains::FLAT);
    }

    #[test]
    fn a_named_preset_is_what_plays_but_the_custom_curve_is_kept() {
        let drawn = EqualizerSettings::FLAT.stepped(0, 6);
        assert_eq!(drawn.preset, EqPreset::Custom);
        assert_eq!(drawn.bands().gain_db(0), 6.0);

        let rock = drawn.with_preset(EqPreset::Rock);
        assert_eq!(rock.bands(), EqPreset::Rock.gains().unwrap());
        assert_eq!(rock.custom, drawn.custom, "the drawn curve is still there");

        let back = rock.with_preset(EqPreset::Custom);
        assert_eq!(back.bands(), drawn.bands());
    }

    /// Flat is the A/B switch: it bypasses the filters without throwing the curve away.
    #[test]
    fn flat_bypasses_without_losing_the_curve() {
        let drawn = EqualizerSettings::FLAT.stepped(9, -4);
        let flat = drawn.with_preset(EqPreset::Flat);
        assert!(flat.is_flat());
        assert_eq!(
            flat.with_preset(EqPreset::Custom).bands(),
            drawn.bands(),
            "switching back has to restore the curve"
        );
    }

    #[test]
    fn editing_a_band_under_a_named_preset_starts_from_that_preset() {
        let rock = EqualizerSettings::FLAT.with_preset(EqPreset::Rock);
        let edited = rock.stepped(5, 2);
        assert_eq!(edited.preset, EqPreset::Custom);
        let expected = EqPreset::Rock.gains().unwrap().stepped(5, 2);
        assert_eq!(edited.bands(), expected);
    }

    #[test]
    fn a_hand_edited_file_is_clamped_and_an_empty_object_is_the_default() {
        let hand_edited: EqualizerSettings =
            serde_json::from_str(r#"{"preset": "custom", "custom": [99,0,0,0,0,0,0,0,0,0]}"#)
                .unwrap();
        assert_eq!(
            hand_edited.clamped().bands().gain_db(0),
            EqBandGains::MAX_DB as f32
        );
        assert_eq!(
            serde_json::from_str::<EqualizerSettings>("{}").unwrap(),
            EqualizerSettings::FLAT
        );
    }

    #[test]
    fn the_whole_thing_round_trips_through_json() {
        let settings = EqualizerSettings::FLAT.stepped(2, -5);
        let text = serde_json::to_string(&settings).unwrap();
        assert_eq!(
            text,
            r#"{"preset":"custom","custom":[0,0,-5,0,0,0,0,0,0,0]}"#
        );
        assert_eq!(
            serde_json::from_str::<EqualizerSettings>(&text).unwrap(),
            settings
        );
    }
}
