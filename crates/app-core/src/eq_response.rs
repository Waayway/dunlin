use crate::eq_point::EqPoint;
use crate::parametric_eq::ParametricEq;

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
    fn log_spacing_handles_degenerate_ranges_without_panicking() {
        assert_eq!(log_spaced_hz(20.0, 20_000.0, 0), Vec::<f32>::new());
        assert_eq!(log_spaced_hz(20.0, 20_000.0, 1), vec![20.0]);
        assert_eq!(log_spaced_hz(0.0, 20_000.0, 5).len(), 1);
    }
}
