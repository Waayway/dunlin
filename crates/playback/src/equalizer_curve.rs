use app_core::{EQ_BAND_CENTRES_HZ, EQ_BAND_Q, EqualizerSettings};
use audio_engine::equalizer::{EqBand, EqCurve};

/// The persisted equalizer -> the curve the engine's `SetEqualizer` takes.
///
/// The two types are deliberately separate, the same arrangement `to_engine_policy` and
/// `source_factory::to_engine_gain` already have: `app-core` owns what the user chose
/// (a preset, ten whole-dB gains, the band layout) and `audio-engine` owns what a filter
/// needs (a frequency, a gain, a Q), so neither crate has to depend on the other.
///
/// The preset is resolved here rather than in the engine: by the time a curve reaches the
/// playback thread, "Rock" is ten numbers.
pub(crate) fn to_engine_curve(equalizer: &EqualizerSettings) -> EqCurve {
    let gains = equalizer.bands();
    EqCurve::new(
        EQ_BAND_CENTRES_HZ
            .iter()
            .enumerate()
            .map(|(index, frequency)| EqBand::new(*frequency, gains.gain_db(index), EQ_BAND_Q)),
    )
}

#[cfg(test)]
mod tests {
    use app_core::{EQ_BAND_COUNT, EqPreset};

    use super::*;

    #[test]
    fn a_flat_curve_becomes_a_curve_the_engine_bypasses() {
        let curve = to_engine_curve(&EqualizerSettings::FLAT);
        assert!(curve.is_flat());
        assert!(curve.bands().is_empty());
    }

    #[test]
    fn one_moved_band_becomes_one_filter_at_that_centre() {
        let settings = EqualizerSettings::FLAT.stepped(5, 6);
        let curve = to_engine_curve(&settings);
        assert_eq!(curve.bands().len(), 1, "only the moved band is sent");
        let band = curve.bands()[0];
        assert_eq!(band.frequency_hz, 1_000.0);
        assert_eq!(band.gain_db, 6.0);
        assert_eq!(band.q, EQ_BAND_Q);
    }

    #[test]
    fn a_named_preset_is_resolved_to_its_ten_gains() {
        let settings = EqualizerSettings::FLAT.with_preset(EqPreset::Rock);
        let curve = to_engine_curve(&settings);
        let gains = EqPreset::Rock.gains().expect("Rock has a curve");
        assert_eq!(EQ_BAND_CENTRES_HZ.len(), EQ_BAND_COUNT);
        for (index, centre) in EQ_BAND_CENTRES_HZ.into_iter().enumerate() {
            let expected = gains.gain_db(index);
            if expected == 0.0 {
                assert!(
                    !curve.bands().iter().any(|band| band.frequency_hz == centre),
                    "a 0 dB band has nothing to filter"
                );
                continue;
            }
            let band = curve
                .bands()
                .iter()
                .find(|band| band.frequency_hz == centre)
                .unwrap_or_else(|| panic!("{centre} Hz is missing from the curve"));
            assert_eq!(band.gain_db, expected);
        }
    }

    /// The custom curve is what plays while `Custom` is chosen, and what is ignored while
    /// a named preset is — the one thing this conversion must not get backwards.
    #[test]
    fn the_custom_curve_only_plays_while_custom_is_chosen() {
        let drawn = EqualizerSettings::FLAT.stepped(0, -6);
        assert_eq!(to_engine_curve(&drawn).bands()[0].gain_db, -6.0);
        let under_flat = drawn.with_preset(EqPreset::Flat);
        assert!(to_engine_curve(&under_flat).is_flat());
    }
}
