//! The graph's axis math: frequency <-> x and dB <-> y, both as plain `0.0..=1.0`
//! fractions of the canvas, independent of gpui so they are trivial to unit test.
//! `graph.rs` is the only module that turns a fraction into a pixel.

use app_core::{EqPoint, GRAPH_SAMPLE_RATE, ParametricEq, response_db};

/// Where `hz` falls on the x axis, as a fraction of the canvas width: 0.0 at
/// [`EqPoint::MIN_FREQUENCY_HZ`], 1.0 at [`EqPoint::MAX_FREQUENCY_HZ`], logarithmic in
/// between — the ear (and the gridlines at 100/1k/10k) hears octaves, not hertz.
pub(super) fn hz_to_fraction(hz: f32) -> f32 {
    let hz = hz.clamp(EqPoint::MIN_FREQUENCY_HZ, EqPoint::MAX_FREQUENCY_HZ);
    (hz / EqPoint::MIN_FREQUENCY_HZ).log10()
        / (EqPoint::MAX_FREQUENCY_HZ / EqPoint::MIN_FREQUENCY_HZ).log10()
}

/// The inverse of [`hz_to_fraction`]: the frequency at x fraction `fraction`, clamped
/// to the axis's own range.
pub(super) fn fraction_to_hz(fraction: f32) -> f32 {
    let fraction = fraction.clamp(0.0, 1.0);
    EqPoint::MIN_FREQUENCY_HZ
        * (EqPoint::MAX_FREQUENCY_HZ / EqPoint::MIN_FREQUENCY_HZ).powf(fraction)
}

/// Where `gain_db` falls on the y axis, as a fraction of the canvas height: 0.0 at the
/// top ([`EqPoint::MAX_GAIN_DB`]), 1.0 at the bottom ([`EqPoint::MIN_GAIN_DB`]) — gpui's
/// y grows downward, same as every other element in this shell.
pub(super) fn db_to_fraction(gain_db: f32) -> f32 {
    let gain_db = gain_db.clamp(EqPoint::MIN_GAIN_DB, EqPoint::MAX_GAIN_DB);
    1.0 - (gain_db - EqPoint::MIN_GAIN_DB) / (EqPoint::MAX_GAIN_DB - EqPoint::MIN_GAIN_DB)
}

/// The inverse of [`db_to_fraction`].
pub(super) fn fraction_to_db(fraction: f32) -> f32 {
    let fraction = fraction.clamp(0.0, 1.0);
    EqPoint::MAX_GAIN_DB - fraction * (EqPoint::MAX_GAIN_DB - EqPoint::MIN_GAIN_DB)
}

/// Where `q` falls on a slider's own 0.0..=1.0 fraction: logarithmic, like the
/// frequency axis, since [`EqPoint::MIN_Q`]..[`EqPoint::MAX_Q`] is a 100x range where a
/// linear slider would spend almost all its travel above 1.0.
pub(super) fn q_to_fraction(q: f32) -> f32 {
    let q = q.clamp(EqPoint::MIN_Q, EqPoint::MAX_Q);
    (q / EqPoint::MIN_Q).log10() / (EqPoint::MAX_Q / EqPoint::MIN_Q).log10()
}

/// The inverse of [`q_to_fraction`].
pub(super) fn fraction_to_q(fraction: f32) -> f32 {
    let fraction = fraction.clamp(0.0, 1.0);
    EqPoint::MIN_Q * (EqPoint::MAX_Q / EqPoint::MIN_Q).powf(fraction)
}

/// How close to the 0 dB detent (as a fraction of the gain slider's own travel) a
/// dragged value has to land to snap to exactly 0 — wide enough to find with a mouse,
/// narrow enough that it never feels like the slider is stuck there.
const GAIN_DETENT_FRACTION: f32 = 0.015;

/// Where `gain_db` falls on a slider's own 0.0..=1.0 fraction: linear, left to right —
/// the opposite sense from [`db_to_fraction`]'s top-to-bottom graph axis, since a
/// horizontal slider's left end is its minimum, not its maximum.
pub(super) fn gain_to_slider_fraction(gain_db: f32) -> f32 {
    let gain_db = gain_db.clamp(EqPoint::MIN_GAIN_DB, EqPoint::MAX_GAIN_DB);
    (gain_db - EqPoint::MIN_GAIN_DB) / (EqPoint::MAX_GAIN_DB - EqPoint::MIN_GAIN_DB)
}

/// The inverse of [`gain_to_slider_fraction`], with a detent: a fraction that would
/// land within [`GAIN_DETENT_FRACTION`] of 0 dB snaps to exactly 0 dB instead, so the
/// flat position is easy to find and stay on by feel alone.
pub(super) fn fraction_to_gain_slider(fraction: f32) -> f32 {
    let fraction = fraction.clamp(0.0, 1.0);
    let zero_fraction = gain_to_slider_fraction(0.0);
    if (fraction - zero_fraction).abs() < GAIN_DETENT_FRACTION {
        return 0.0;
    }
    EqPoint::MIN_GAIN_DB + fraction * (EqPoint::MAX_GAIN_DB - EqPoint::MIN_GAIN_DB)
}

/// Where the drawn curve sits on the y axis at x fraction `x` — the same sampling
/// `graph.rs`'s own `paint_curve` draws from, reused here so curve-grab's "is the
/// pointer near the curve" tests against exactly the curve that is visibly on screen.
pub(super) fn curve_y_fraction(points: &ParametricEq, preamp_db: f32, x: f32) -> f32 {
    let hz = fraction_to_hz(x);
    let db = response_db(points, preamp_db, hz, GRAPH_SAMPLE_RATE) as f32;
    db_to_fraction(db)
}

/// Whether a point at y fraction `at_y` counts as "on" a curve whose own y there is
/// `curve_y`, within `max_distance` — curve-grab's vertical tolerance, and the same
/// test a hover cursor asks to decide whether to show as grabbable.
pub(super) fn near_curve(at_y: f32, curve_y: f32, max_distance: f32) -> bool {
    (at_y - curve_y).abs() <= max_distance
}

/// The index of the point in `x_fractions` whose x is nearest `at_x` — curve-grab's
/// "which point does this x belong to". Always `Some` for a non-empty list: unlike
/// [`nearest`], an x already known to be on the curve is never "too far" from every
/// point, since the curve exists everywhere.
pub(super) fn nearest_by_x(x_fractions: &[f32], at_x: f32) -> Option<usize> {
    x_fractions
        .iter()
        .enumerate()
        .map(|(index, &x)| (index, (x - at_x).abs()))
        .min_by(|a, b| a.1.partial_cmp(&b.1).expect("a distance is never NaN"))
        .map(|(index, _)| index)
}

/// A peaking band's -3 dB bandwidth in octaves, for a given Q — the standard
/// relationship `BW = 2·asinh(1/(2Q)) / ln(2)`. At `Q = 1.41` (the ten-band equalizer's
/// own Q) this comes out to almost exactly one octave, which is the spacing that made
/// its ISO centres meet rather than leaving a dip or piling up — see
/// [`app_core::EQ_BAND_Q`]'s own docs. Used only to draw the selected point's faint
/// shaded region; the engine never needs it; it designs the filter directly from Q.
pub(super) fn q_bandwidth_octaves(q: f32) -> f32 {
    if q <= 0.0 {
        return 0.0;
    }
    2.0 * (1.0 / (2.0 * q)).asinh() / std::f32::consts::LN_2
}

/// The index of the point in `positions` (each an (x, y) fraction pair) nearest `at`,
/// provided it is within `max_distance` — the hit test behind clicking a handle,
/// right-clicking it, and finding which one a wheel/shift-drag's Q change belongs to.
/// `None` for an empty list or when nothing is close enough.
pub(super) fn nearest(
    positions: &[(f32, f32)],
    at: (f32, f32),
    max_distance: f32,
) -> Option<usize> {
    positions
        .iter()
        .enumerate()
        .map(|(index, &(x, y))| (index, ((x - at.0).powi(2) + (y - at.1).powi(2)).sqrt()))
        .filter(|&(_, distance)| distance <= max_distance)
        .min_by(|a, b| a.1.partial_cmp(&b.1).expect("a distance is never NaN"))
        .map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frequency_axis_spans_its_whole_range() {
        assert_eq!(hz_to_fraction(EqPoint::MIN_FREQUENCY_HZ), 0.0);
        assert_eq!(hz_to_fraction(EqPoint::MAX_FREQUENCY_HZ), 1.0);
        assert!((hz_to_fraction(200.0) - hz_to_fraction(20.0)).abs() > 0.0);
    }

    #[test]
    fn the_frequency_axis_is_monotonic_and_round_trips() {
        let mut last = -1.0;
        for hz in [20.0, 50.0, 100.0, 440.0, 1_000.0, 5_000.0, 20_000.0] {
            let fraction = hz_to_fraction(hz);
            assert!(fraction > last, "{hz} Hz did not increase the fraction");
            last = fraction;
            assert!(
                (fraction_to_hz(fraction) - hz).abs() < 0.5,
                "{hz} Hz round-tripped to {}",
                fraction_to_hz(fraction)
            );
        }
    }

    #[test]
    fn equal_frequency_ratios_are_equal_x_distances() {
        // 100->200 and 1000->2000 are both one octave, so the gap between them on a log
        // axis has to be the same, which is the whole point of a log axis.
        let one_octave_low = hz_to_fraction(200.0) - hz_to_fraction(100.0);
        let one_octave_high = hz_to_fraction(2_000.0) - hz_to_fraction(1_000.0);
        assert!(
            (one_octave_low - one_octave_high).abs() < 1e-5,
            "{one_octave_low} vs {one_octave_high}"
        );
    }

    #[test]
    fn the_gain_axis_puts_the_top_at_the_maximum_and_the_bottom_at_the_minimum() {
        assert_eq!(db_to_fraction(EqPoint::MAX_GAIN_DB), 0.0);
        assert_eq!(db_to_fraction(EqPoint::MIN_GAIN_DB), 1.0);
        assert_eq!(db_to_fraction(0.0), 0.5);
    }

    #[test]
    fn the_gain_axis_round_trips() {
        for db in [-15.0, -6.0, 0.0, 3.0, 15.0] {
            let fraction = db_to_fraction(db);
            assert!(
                (fraction_to_db(fraction) - db).abs() < 1e-4,
                "{db} dB round-tripped to {}",
                fraction_to_db(fraction)
            );
        }
    }

    #[test]
    fn out_of_range_inputs_are_clamped_rather_than_extrapolated() {
        assert_eq!(hz_to_fraction(1.0), 0.0);
        assert_eq!(hz_to_fraction(100_000.0), 1.0);
        assert_eq!(db_to_fraction(99.0), 0.0);
        assert_eq!(db_to_fraction(-99.0), 1.0);
        assert_eq!(fraction_to_hz(-1.0), EqPoint::MIN_FREQUENCY_HZ);
        assert_eq!(fraction_to_hz(2.0), EqPoint::MAX_FREQUENCY_HZ);
    }

    #[test]
    fn nearest_picks_the_closest_point_within_range() {
        let positions = [(0.1, 0.5), (0.5, 0.5), (0.9, 0.5)];
        assert_eq!(nearest(&positions, (0.52, 0.5), 0.2), Some(1));
        assert_eq!(nearest(&positions, (0.0, 0.5), 0.2), Some(0));
    }

    #[test]
    fn the_classic_q_is_about_one_octave_wide() {
        let bandwidth = q_bandwidth_octaves(1.41);
        assert!(
            (bandwidth - 1.0).abs() < 0.02,
            "Q=1.41 should be about one octave wide, measured {bandwidth}"
        );
    }

    #[test]
    fn a_higher_q_is_narrower() {
        assert!(q_bandwidth_octaves(10.0) < q_bandwidth_octaves(1.0));
        assert!(q_bandwidth_octaves(1.0) < q_bandwidth_octaves(0.1));
    }

    #[test]
    fn nearest_is_none_when_nothing_is_close_enough_or_the_list_is_empty() {
        let positions = [(0.1, 0.5)];
        assert_eq!(nearest(&positions, (0.9, 0.5), 0.2), None);
        assert_eq!(nearest(&[], (0.5, 0.5), 10.0), None);
    }

    #[test]
    fn curve_y_fraction_matches_a_peaks_own_centre_gain() {
        use app_core::BandKind;
        let eq = ParametricEq::new([EqPoint::new(BandKind::Peak, 1_000.0, 6.0, 1.41, true)]);
        let x = hz_to_fraction(1_000.0);
        let y = curve_y_fraction(&eq, 0.0, x);
        // +6 dB is above the 0 dB centre, so its y fraction is less than one half.
        assert!(y < db_to_fraction(0.0), "y={y}");
        assert!((y - db_to_fraction(6.0)).abs() < 0.01, "y={y}");
    }

    #[test]
    fn near_curve_is_true_only_within_the_given_distance() {
        assert!(near_curve(0.5, 0.5, 0.05));
        assert!(near_curve(0.52, 0.5, 0.05));
        assert!(!near_curve(0.6, 0.5, 0.05));
    }

    #[test]
    fn nearest_by_x_picks_the_closest_point_and_is_never_none_when_non_empty() {
        let xs = [0.1, 0.5, 0.9];
        assert_eq!(nearest_by_x(&xs, 0.45), Some(1));
        assert_eq!(nearest_by_x(&xs, 0.0), Some(0));
        assert_eq!(nearest_by_x(&xs, 1.0), Some(2));
        assert_eq!(nearest_by_x(&[], 0.5), None);
    }

    #[test]
    fn the_q_slider_spans_its_whole_range_and_round_trips() {
        assert_eq!(q_to_fraction(EqPoint::MIN_Q), 0.0);
        assert_eq!(q_to_fraction(EqPoint::MAX_Q), 1.0);
        for q in [0.1, 0.5, 1.41, 5.0, 10.0] {
            let fraction = q_to_fraction(q);
            assert!(
                (fraction_to_q(fraction) - q).abs() < 1e-3,
                "{q} round-tripped to {}",
                fraction_to_q(fraction)
            );
        }
    }

    #[test]
    fn the_gain_slider_puts_the_left_at_the_minimum_and_the_right_at_the_maximum() {
        assert_eq!(gain_to_slider_fraction(EqPoint::MIN_GAIN_DB), 0.0);
        assert_eq!(gain_to_slider_fraction(EqPoint::MAX_GAIN_DB), 1.0);
        assert_eq!(gain_to_slider_fraction(0.0), 0.5);
    }

    #[test]
    fn the_gain_slider_round_trips_away_from_the_detent() {
        for db in [-15.0, -6.0, 3.0, 15.0] {
            let fraction = gain_to_slider_fraction(db);
            assert!(
                (fraction_to_gain_slider(fraction) - db).abs() < 1e-4,
                "{db} dB round-tripped to {}",
                fraction_to_gain_slider(fraction)
            );
        }
    }

    #[test]
    fn the_gain_slider_snaps_to_exactly_zero_near_its_centre() {
        let centre = gain_to_slider_fraction(0.0);
        assert_eq!(fraction_to_gain_slider(centre + 0.005), 0.0);
        assert_eq!(fraction_to_gain_slider(centre - 0.005), 0.0);
        assert_ne!(fraction_to_gain_slider(centre + 0.05), 0.0);
    }
}
