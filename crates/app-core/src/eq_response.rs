use crate::eq_point::EqPoint;
use crate::parametric_eq::ParametricEq;

/// A representative rate for the graph and the clip warning: the engine computes the
/// true headroom at whatever rate it is actually playing, but the settings page draws
/// its curve before any track is loaded, when no real rate is known yet. 48 kHz keeps
/// every point this crate's range allows (up to 20 kHz) comfortably below Nyquist.
pub const GRAPH_SAMPLE_RATE: u32 = 48_000;

/// How many points of [`log_spaced_hz`] the graph and the peak search cost. Dense
/// enough that two neighbouring points' overlap cannot hide between two grid steps (at
/// 256 points across three decades that is nearly 100 per decade).
pub const GRAPH_POINTS: usize = 256;

/// The combined dB response of `points` plus `preamp_db`, at `frequency_hz`, at
/// `sample_rate` — what the settings page's graph draws and what headroom/clip warnings
/// are computed from.
///
/// Built from `eq_design::design`/`magnitude_db`, the exact functions `audio_engine`
/// designs its live filters from, so the curve drawn here is the curve actually
/// playing, not a second formula that could drift from it.
pub fn response_db(
    points: &ParametricEq,
    preamp_db: f32,
    frequency_hz: f32,
    sample_rate: u32,
) -> f64 {
    let preamp = if preamp_db.is_finite() {
        preamp_db as f64
    } else {
        0.0
    };
    preamp
        + points
            .points
            .iter()
            .map(|point| point_response_db(point, frequency_hz, sample_rate))
            .sum::<f64>()
}

/// Where a point's own handle should sit on the y axis: for a kind that reads gain
/// this is exactly `gain_db` (the handle shows what was dialled in, by definition on
/// the curve for an isolated point), but a low-pass/high-pass has no gain to show —
/// its handle instead sits at that point's own response at its own frequency, the
/// same `eq_design::design` the curve and the engine use, so it lands exactly on the
/// line it draws (flat at the Butterworth default, a resonant bump above it) rather
/// than at a stale `gain_db` the UI never let the owner edit in the first place.
pub fn point_handle_db(point: &EqPoint, sample_rate: u32) -> f64 {
    if point.kind.uses_gain() {
        point.gain_db as f64
    } else {
        point_response_db(point, point.frequency_hz, sample_rate)
    }
}

fn point_response_db(point: &EqPoint, frequency_hz: f32, sample_rate: u32) -> f64 {
    if point.is_flat() {
        return 0.0;
    }
    let spec = eq_design::BandSpec {
        kind: point.kind,
        frequency_hz: point.frequency_hz,
        gain_db: point.gain_db,
        q: point.q,
    };
    match eq_design::design(&spec, sample_rate) {
        Some(coefficients) => {
            eq_design::magnitude_db(&coefficients, frequency_hz as f64, sample_rate as f64)
        }
        None => 0.0,
    }
}

/// The loudest the bands alone get anywhere in the audible range, in dB, never below 0
/// — the figure the settings page's clip warning and "auto preamp" button are built
/// from. Preamp-free on purpose: it is a question about the bands ("how far would this
/// curve push something up"), and the preamp is the answer, not part of the question.
///
/// Searched rather than read off the largest point's own gain, the same reason
/// `audio_engine::equalizer::EqCurve::peak_gain_db` searches: two neighbouring boosted
/// points overlap, so the curve can be worth more between them than either is alone.
pub fn peak_boost_db(points: &ParametricEq) -> f64 {
    let mut frequencies = log_spaced_hz(
        EqPoint::MIN_FREQUENCY_HZ,
        EqPoint::MAX_FREQUENCY_HZ,
        GRAPH_POINTS,
    );
    frequencies.extend(points.points.iter().map(|point| point.frequency_hz));
    frequencies
        .into_iter()
        .map(|hz| response_db(points, 0.0, hz, GRAPH_SAMPLE_RATE))
        .fold(0.0f64, f64::max)
}

/// The one-click "auto preamp" answer: enough pull-down to keep [`peak_boost_db`] at or
/// under 0 dB, clamped to the pre-amp's own range. 0 dB (no change) for a curve that
/// only cuts — there is nothing to protect against, and pulling the level down as well
/// would undo a cut the user did not ask to undo.
pub fn auto_preamp_db(points: &ParametricEq) -> f32 {
    let peak = peak_boost_db(points);
    if peak <= 0.0 {
        0.0
    } else {
        (-peak as f32).clamp(crate::PREAMP_MIN_DB, crate::PREAMP_MAX_DB)
    }
}

/// `count` log-spaced frequencies from `low_hz` to `high_hz` inclusive — the x-axis the
/// settings page's graph samples [`response_db`] at. Log-spaced because the ear (and the
/// graph's own frequency axis) hears octaves, not hertz: a linear sweep would spend 90%
/// of its points above 2 kHz and almost none below 200 Hz.
pub fn log_spaced_hz(low_hz: f32, high_hz: f32, count: usize) -> Vec<f32> {
    if count == 0 {
        return Vec::new();
    }
    if count == 1 || low_hz <= 0.0 || high_hz <= low_hz {
        return vec![low_hz.max(0.0)];
    }
    let ratio = (high_hz / low_hz).powf(1.0 / (count - 1) as f32);
    (0..count)
        .map(|step| low_hz * ratio.powi(step as i32))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eq_point::BandKind;

    const RATE: u32 = 48_000;

    #[test]
    fn a_flat_curve_responds_at_zero_everywhere() {
        let flat = ParametricEq::default();
        for frequency in [20.0, 100.0, 1_000.0, 10_000.0, 20_000.0] {
            assert_eq!(response_db(&flat, 0.0, frequency, RATE), 0.0);
        }
    }

    #[test]
    fn the_preamp_shifts_the_whole_curve() {
        let flat = ParametricEq::default();
        assert_eq!(response_db(&flat, -6.0, 1_000.0, RATE), -6.0);
        assert!(response_db(&flat, f32::NAN, 1_000.0, RATE).is_finite());
    }

    #[test]
    fn a_peaks_response_here_matches_the_engines_own_design() {
        let eq = ParametricEq::new([EqPoint::new(BandKind::Peak, 1_000.0, 6.0, 1.41, true)]);
        let measured = response_db(&eq, 0.0, 1_000.0, RATE);
        assert!((measured - 6.0).abs() < 0.01, "measured {measured}");
    }

    #[test]
    fn points_sum_the_same_way_cascaded_filters_do() {
        let eq = ParametricEq::new([
            EqPoint::new(BandKind::Peak, 1_000.0, 6.0, 1.41, true),
            EqPoint::new(BandKind::Peak, 1_000.0, 6.0, 1.41, true),
        ]);
        let one = response_db(
            &ParametricEq::new([EqPoint::new(BandKind::Peak, 1_000.0, 6.0, 1.41, true)]),
            0.0,
            1_000.0,
            RATE,
        );
        let two = response_db(&eq, 0.0, 1_000.0, RATE);
        assert!(
            (two - one * 2.0).abs() < 0.01,
            "measured {two}, wanted {}",
            one * 2.0
        );
    }

    #[test]
    fn a_disabled_point_contributes_nothing() {
        let eq = ParametricEq::new([EqPoint::new(BandKind::Peak, 1_000.0, 12.0, 1.41, false)]);
        assert_eq!(response_db(&eq, 0.0, 1_000.0, RATE), 0.0);
    }

    #[test]
    fn log_spacing_covers_the_whole_range_and_is_monotonic() {
        let points = log_spaced_hz(20.0, 20_000.0, 256);
        assert_eq!(points.len(), 256);
        assert_eq!(points[0], 20.0);
        assert!((points[255] - 20_000.0).abs() < 1.0, "{}", points[255]);
        for pair in points.windows(2) {
            assert!(pair[1] > pair[0], "{pair:?} is not increasing");
        }
    }

    #[test]
    fn the_peak_boost_of_one_band_is_its_own_gain() {
        let eq = ParametricEq::new([EqPoint::new(BandKind::Peak, 1_000.0, 6.0, 1.41, true)]);
        let peak = peak_boost_db(&eq);
        assert!((peak - 6.0).abs() < 0.1, "peak was {peak}");
    }

    #[test]
    fn a_curve_that_only_cuts_has_no_peak_boost() {
        let eq = ParametricEq::new([EqPoint::new(BandKind::Peak, 1_000.0, -6.0, 1.41, true)]);
        assert_eq!(peak_boost_db(&eq), 0.0);
    }

    #[test]
    fn two_neighbouring_boosts_peak_higher_than_either_of_them() {
        let eq = ParametricEq::new([
            EqPoint::new(BandKind::Peak, 1_000.0, 6.0, 1.41, true),
            EqPoint::new(BandKind::Peak, 2_000.0, 6.0, 1.41, true),
        ]);
        let peak = peak_boost_db(&eq);
        assert!(peak > 6.5, "the overlap has to show up: {peak}");
        assert!(peak < 12.0, "two 6 dB bands cannot be worth 12: {peak}");
    }

    #[test]
    fn auto_preamp_cancels_the_peak_boost_exactly() {
        let eq = ParametricEq::new([EqPoint::new(BandKind::Peak, 1_000.0, 6.0, 1.41, true)]);
        let preamp = auto_preamp_db(&eq);
        assert!((preamp - -6.0).abs() < 0.1, "preamp was {preamp}");
        let total = peak_boost_db(&eq) + preamp as f64;
        assert!(
            total.abs() < 0.2,
            "the peak should land at 0 dB, not {total}"
        );
    }

    #[test]
    fn auto_preamp_does_nothing_for_a_curve_that_only_cuts() {
        let eq = ParametricEq::new([EqPoint::new(BandKind::Peak, 1_000.0, -9.0, 1.41, true)]);
        assert_eq!(auto_preamp_db(&eq), 0.0);
    }

    #[test]
    fn auto_preamp_is_clamped_to_its_own_range() {
        let loud = ParametricEq::new([
            EqPoint::new(BandKind::Peak, 1_000.0, 15.0, 1.41, true),
            EqPoint::new(BandKind::Peak, 1_100.0, 15.0, 1.41, true),
            EqPoint::new(BandKind::Peak, 1_200.0, 15.0, 1.41, true),
        ]);
        assert_eq!(auto_preamp_db(&loud), crate::PREAMP_MIN_DB);
    }

    #[test]
    fn a_peak_handle_reads_its_own_gain_exactly() {
        let point = EqPoint::new(BandKind::Peak, 1_000.0, 6.0, 1.41, true);
        assert_eq!(point_handle_db(&point, RATE), 6.0);
    }

    #[test]
    fn a_low_pass_handle_ignores_a_stale_gain_and_sits_at_its_own_response() {
        let point = EqPoint {
            gain_db: -1.0,
            ..EqPoint::new(BandKind::LowPass, 1_000.0, 0.0, 0.707, true)
        };
        // Q = 0.707 is the flat Butterworth corner: exactly -3 dB there by
        // definition, regardless of the stored (inapplicable) gain of -1.0 dB.
        let handle = point_handle_db(&point, RATE);
        assert!((handle - -3.0).abs() < 0.1, "handle was {handle}, not ~-3");
    }

    #[test]
    fn a_resonant_low_pass_handle_sits_at_its_own_bump_not_at_zero() {
        let point = EqPoint::new(BandKind::LowPass, 1_000.0, 0.0, 5.0, true);
        let handle = point_handle_db(&point, RATE);
        assert!(
            handle > 1.0,
            "a high-Q low-pass should bump above 0: {handle}"
        );
    }

    #[test]
    fn log_spacing_handles_degenerate_ranges_without_panicking() {
        assert_eq!(log_spaced_hz(20.0, 20_000.0, 0), Vec::<f32>::new());
        assert_eq!(log_spaced_hz(20.0, 20_000.0, 1), vec![20.0]);
        assert_eq!(log_spaced_hz(0.0, 20_000.0, 5).len(), 1);
    }
}
