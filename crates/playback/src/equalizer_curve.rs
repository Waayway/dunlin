use app_core::{BandKind, EqPoint, EqualizerSettings};
use audio_engine::engine::Command;
use audio_engine::equalizer::{BandKind as EngineBandKind, EqBand, EqCurve};

/// The `Command` a resolved [`EqualizerSettings`] becomes — shared by
/// `EnginePlayer::set_equalizer_profiles` (a settings-page edit) and the event thread's
/// `EngineEvent::OutputChanged` handler (an output switch), so both send exactly the
/// same lightweight command for the same settings.
pub(crate) fn equalizer_command(equalizer: &EqualizerSettings) -> Command {
    Command::SetEqualizer {
        curve: to_engine_curve(equalizer),
        preamp_db: equalizer.preamp_db,
        auto_headroom: equalizer.auto_headroom,
    }
}

/// The persisted equalizer -> the curve the engine's `SetEqualizer` takes.
///
/// The two types are deliberately separate, the same arrangement `to_engine_policy` and
/// `source_factory::to_engine_gain` already have: `app-core` owns what the user chose
/// (a preset, the drawn points, the band layout) and `audio-engine` owns what a filter
/// needs (a kind, a frequency, a gain, a Q), so neither crate has to depend on the
/// other. [`EqualizerSettings::preamp_db`] goes to the engine separately — see
/// `EngineAudioPlayer::set_equalizer` — since it is not one of the bands.
///
/// The preset is resolved here rather than in the engine: by the time a curve reaches
/// the playback thread, "Rock" is ten points.
pub(crate) fn to_engine_curve(equalizer: &EqualizerSettings) -> EqCurve {
    EqCurve::new(equalizer.points().points.iter().map(to_engine_band))
}

fn to_engine_band(point: &EqPoint) -> EqBand {
    EqBand {
        kind: to_engine_kind(point.kind),
        frequency_hz: point.frequency_hz,
        gain_db: point.gain_db,
        q: point.q,
        enabled: point.enabled,
    }
}

/// `app_core::BandKind` and `audio_engine::equalizer::BandKind` are the same enum,
/// re-exported from `eq_design` by both crates (the one thing this phase's parametric
/// points and bands deliberately do share, since there is nothing product-specific
/// about "which of five shapes"). This still has to go through a `match` rather than a
/// plain cast, so a kind either crate adds in the future fails to compile here instead
/// of silently mapping to the wrong shape.
fn to_engine_kind(kind: BandKind) -> EngineBandKind {
    match kind {
        BandKind::Peak => EngineBandKind::Peak,
        BandKind::LowShelf => EngineBandKind::LowShelf,
        BandKind::HighShelf => EngineBandKind::HighShelf,
        BandKind::LowPass => EngineBandKind::LowPass,
        BandKind::HighPass => EngineBandKind::HighPass,
    }
}

#[cfg(test)]
mod tests {
    use app_core::EqPreset;

    use super::*;

    #[test]
    fn a_flat_curve_becomes_a_curve_the_engine_bypasses() {
        let curve = to_engine_curve(&EqualizerSettings::flat());
        assert!(curve.is_flat());
        assert!(curve.bands().is_empty());
    }

    #[test]
    fn one_moved_point_becomes_one_filter_at_that_spot() {
        let point = EqPoint::new(BandKind::Peak, 1_000.0, 6.0, 1.41, true);
        let settings = EqualizerSettings::flat().with_point_updated(0, point);
        let curve = to_engine_curve(&settings);
        assert_eq!(curve.bands().len(), 1, "only the moved point is sent");
        let band = curve.bands()[0];
        assert_eq!(band.frequency_hz, 1_000.0);
        assert_eq!(band.gain_db, 6.0);
        assert_eq!(band.q, 1.41);
        assert_eq!(band.kind, EngineBandKind::Peak);
    }

    #[test]
    fn every_kind_maps_onto_its_engine_equivalent() {
        for (app_kind, expected) in [
            (BandKind::Peak, EngineBandKind::Peak),
            (BandKind::LowShelf, EngineBandKind::LowShelf),
            (BandKind::HighShelf, EngineBandKind::HighShelf),
            (BandKind::LowPass, EngineBandKind::LowPass),
            (BandKind::HighPass, EngineBandKind::HighPass),
        ] {
            assert_eq!(to_engine_kind(app_kind), expected);
        }
    }

    /// A disabled point is a flat band to the engine, same as a 0 dB peak — it is the
    /// settings page's job to keep the point's own numbers around for when it is
    /// re-enabled, not this conversion's.
    #[test]
    fn a_disabled_point_is_flat_to_the_engine() {
        let point = EqPoint::new(BandKind::LowPass, 8_000.0, 0.0, 0.707, false);
        let settings = EqualizerSettings::flat().with_point_updated(0, point);
        let curve = to_engine_curve(&settings);
        assert!(curve.is_flat());
    }

    #[test]
    fn a_named_preset_is_resolved_to_its_ten_points() {
        let settings = EqualizerSettings::flat().with_preset(EqPreset::Rock);
        let curve = to_engine_curve(&settings);
        let points = EqPreset::Rock.points().expect("Rock has points");
        assert_eq!(curve.bands().len(), points.points.len());
        for (band, point) in curve.bands().iter().zip(&points.points) {
            assert_eq!(band.frequency_hz, point.frequency_hz);
            assert_eq!(band.gain_db, point.gain_db);
        }
    }

    /// The custom curve is what plays while `Custom` is chosen, and what is ignored while
    /// a named preset is — the one thing this conversion must not get backwards.
    #[test]
    fn the_custom_curve_only_plays_while_custom_is_chosen() {
        let point = EqPoint::new(BandKind::Peak, 1_000.0, -6.0, 1.41, true);
        let drawn = EqualizerSettings::flat().with_point_updated(0, point);
        assert_eq!(to_engine_curve(&drawn).bands()[0].gain_db, -6.0);
        let under_flat = drawn.with_preset(EqPreset::Flat);
        assert!(to_engine_curve(&under_flat).is_flat());
    }
}
