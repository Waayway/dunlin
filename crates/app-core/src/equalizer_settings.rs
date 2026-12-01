use serde::{Deserialize, Serialize};

use crate::eq_point::EqPoint;
use crate::eq_preset::EqPreset;
use crate::parametric_eq::ParametricEq;

/// How far the pre-amp can be pulled down or pushed up, in dB. The ceiling is well below
/// [`EqPoint::MAX_GAIN_DB`]: the pre-amp is meant to make room for a boost, not add one
/// of its own, and +6 dB of headroom is already as much as a quiet, uncompressed
/// recording should ever need.
pub const PREAMP_MIN_DB: f32 = -15.0;
pub const PREAMP_MAX_DB: f32 = 6.0;

/// The whole equalizer as it is persisted and as the player is told about it: which
/// preset is chosen, the curve the user drew, and the pre-amp.
///
/// The preset and the custom curve are kept at once on purpose. The custom curve
/// survives a trip through Flat and back, which is what makes "Flat" usable as an A/B
/// switch rather than a way to lose a curve the user spent a minute on — and it means
/// the file says what the user chose, not only what it works out to. The pre-amp is
/// independent of both: it applies before the bands (see `audio_engine::equalizer`'s
/// module docs) whichever preset or curve is in force, and does not move when the
/// preset does.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct EqualizerSettings {
    pub preset: EqPreset,
    /// The curve behind [`EqPreset::Custom`]. Edited by dragging a point on the
    /// settings page's graph, ignored while a named preset is chosen.
    pub custom: ParametricEq,
    pub preamp_db: f32,
}

impl EqualizerSettings {
    /// Flat, with a flat custom curve and no pre-amp: what a fresh install plays, and
    /// the one state the engine is required to pass through bit for bit.
    pub fn flat() -> Self {
        Self::default()
    }

    /// The points actually in force: the preset's own, or the custom ones.
    pub fn points(&self) -> ParametricEq {
        self.preset.points().unwrap_or_else(|| self.custom.clone())
    }

    /// Whether the equalizer does nothing — a flat preset, a custom curve that happens
    /// to be all flat points, and no pre-amp. The engine bypasses its filters entirely
    /// in this case.
    pub fn is_flat(&self) -> bool {
        self.points().is_flat() && self.preamp_db == 0.0
    }

    /// The same settings with every range re-applied, for a hand-edited file.
    pub fn clamped(self) -> Self {
        Self {
            preset: self.preset,
            custom: self.custom.clamped(),
            preamp_db: if self.preamp_db.is_finite() {
                self.preamp_db.clamp(PREAMP_MIN_DB, PREAMP_MAX_DB)
            } else {
                0.0
            },
        }
    }

    /// Picks a preset. The custom curve is kept as it is, so coming back to
    /// [`EqPreset::Custom`] finds it again.
    pub fn with_preset(self, preset: EqPreset) -> Self {
        Self { preset, ..self }
    }

    pub fn with_preamp_db(self, preamp_db: f32) -> Self {
        Self {
            preamp_db: preamp_db.clamp(PREAMP_MIN_DB, PREAMP_MAX_DB),
            ..self
        }
    }

    /// Moves point `index` of the *custom* curve and selects it.
    ///
    /// Editing a point while a named preset is showing starts the custom curve from
    /// that preset's own points rather than from whatever was stored before, so
    /// dragging a point while "Rock" is on keeps the rest of Rock instead of jumping to
    /// an unrelated curve.
    pub fn with_point_updated(self, index: usize, point: EqPoint) -> Self {
        Self {
            preset: EqPreset::Custom,
            custom: self.points().with_point_updated(index, point),
            preamp_db: self.preamp_db,
        }
    }

    /// Adds a point to the custom curve (starting from the current preset's points, as
    /// [`Self::with_point_updated`] does) and selects it.
    pub fn with_point_added(self, point: EqPoint) -> Self {
        Self {
            preset: EqPreset::Custom,
            custom: self.points().with_point_added(point),
            preamp_db: self.preamp_db,
        }
    }

    /// Removes a point from the custom curve (starting from the current preset's
    /// points) and selects it.
    pub fn with_point_removed(self, index: usize) -> Self {
        Self {
            preset: EqPreset::Custom,
            custom: self.points().with_point_removed(index),
            preamp_db: self.preamp_db,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eq_point::BandKind;

    #[test]
    fn a_fresh_install_is_flat_and_bypassed() {
        assert_eq!(EqualizerSettings::default(), EqualizerSettings::flat());
        assert!(EqualizerSettings::flat().is_flat());
        assert!(EqualizerSettings::flat().points().is_flat());
    }

    #[test]
    fn a_named_preset_is_what_plays_but_the_custom_curve_is_kept() {
        let point = EqPoint::new(BandKind::Peak, 1_000.0, 6.0, 1.41, true);
        let drawn = EqualizerSettings::flat().with_point_updated(0, point);
        assert_eq!(drawn.preset, EqPreset::Custom);
        assert_eq!(drawn.points().points[0].gain_db, 6.0);

        let rock = drawn.clone().with_preset(EqPreset::Rock);
        assert_eq!(rock.points(), EqPreset::Rock.points().unwrap());
        assert_eq!(rock.custom, drawn.custom, "the drawn curve is still there");

        let back = rock.with_preset(EqPreset::Custom);
        assert_eq!(back.points(), drawn.points());
    }

    /// Flat is the A/B switch: it bypasses the filters without throwing the curve away.
    #[test]
    fn flat_bypasses_without_losing_the_curve() {
        let point = EqPoint::new(BandKind::Peak, 16_000.0, -4.0, 1.41, true);
        let drawn = EqualizerSettings::flat().with_point_updated(0, point);
        let flat = drawn.clone().with_preset(EqPreset::Flat);
        assert!(flat.is_flat());
        assert_eq!(
            flat.with_preset(EqPreset::Custom).points(),
            drawn.points(),
            "switching back has to restore the curve"
        );
    }

    #[test]
    fn editing_a_point_under_a_named_preset_starts_from_that_presets_points() {
        let rock = EqualizerSettings::flat().with_preset(EqPreset::Rock);
        let edited =
            rock.with_point_updated(5, EqPoint::new(BandKind::Peak, 1_000.0, 2.0, 1.41, true));
        assert_eq!(edited.preset, EqPreset::Custom);
        let mut expected = EqPreset::Rock.points().unwrap();
        expected.points[5].gain_db = 2.0;
        assert_eq!(edited.points(), expected);
    }

    #[test]
    fn the_preamp_is_independent_of_the_preset_and_clamped() {
        let settings = EqualizerSettings::flat()
            .with_preamp_db(-3.0)
            .with_preset(EqPreset::Rock);
        assert_eq!(settings.preamp_db, -3.0);
        assert!(!settings.is_flat(), "a non-zero pre-amp is not flat");

        let clamped = EqualizerSettings::flat().with_preamp_db(99.0);
        assert_eq!(clamped.preamp_db, PREAMP_MAX_DB);
        let clamped_low = EqualizerSettings::flat().with_preamp_db(-99.0);
        assert_eq!(clamped_low.preamp_db, PREAMP_MIN_DB);
    }

    #[test]
    fn a_hand_edited_file_is_clamped_and_an_empty_object_is_the_default() {
        let hand_edited: EqualizerSettings = serde_json::from_str(
            r#"{"preset": "custom", "custom": {"points": []}, "preamp_db": 999}"#,
        )
        .unwrap();
        let clamped = hand_edited.clamped();
        assert_eq!(
            clamped.custom.points.len(),
            1,
            "the floor of one point must hold"
        );
        assert_eq!(clamped.preamp_db, PREAMP_MAX_DB);
        assert_eq!(
            serde_json::from_str::<EqualizerSettings>("{}").unwrap(),
            EqualizerSettings::flat()
        );
    }

    #[test]
    fn the_whole_thing_round_trips_through_json() {
        let settings = EqualizerSettings::flat()
            .with_point_updated(0, EqPoint::new(BandKind::HighPass, 200.0, 0.0, 0.707, true))
            .with_preamp_db(-2.0);
        let text = serde_json::to_string(&settings).unwrap();
        assert_eq!(
            serde_json::from_str::<EqualizerSettings>(&text).unwrap(),
            settings
        );
    }

    #[test]
    fn adding_and_removing_a_point_selects_custom() {
        let added = EqualizerSettings::flat()
            .with_preset(EqPreset::Rock)
            .with_point_added(EqPoint::new(BandKind::LowPass, 10_000.0, 0.0, 0.707, true));
        assert_eq!(added.preset, EqPreset::Custom);
        assert_eq!(added.points().points.len(), 11);

        let removed = added.with_point_removed(0);
        assert_eq!(removed.points().points.len(), 10);
    }
}
