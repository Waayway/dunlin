//! The brief's own claims about each kind, checked against the formulas in `design.rs`:
//! a peaking band is worth its own gain at its centre, a shelf settles at its gain far
//! from the corner and at half of it at the corner, and a low/high-pass is -3 dB at the
//! cutoff for a Q of 0.707.

use super::*;

const RATE: u32 = 48_000;

fn spec(kind: BandKind, frequency_hz: f32, gain_db: f32, q: f32) -> BandSpec {
    BandSpec {
        kind,
        frequency_hz,
        gain_db,
        q,
    }
}

fn response(kind: BandKind, frequency_hz: f32, gain_db: f32, q: f32, at: f32) -> f64 {
    let coefficients =
        design(&spec(kind, frequency_hz, gain_db, q), RATE).expect("the band designs");
    magnitude_db(&coefficients, at as f64, RATE as f64)
}

#[test]
fn a_peak_measures_its_own_gain_at_its_centre() {
    for gain in [-12.0, -6.0, -1.0, 1.0, 6.0, 12.0] {
        let measured = response(BandKind::Peak, 1_000.0, gain, 1.41, 1_000.0);
        assert!(
            (measured - gain as f64).abs() < 0.01,
            "{gain} dB at 1 kHz measured {measured}"
        );
    }
}

/// The brief's own example: "+6 dB shelf is +6 dB far above the corner and +3 dB at the
/// corner".
#[test]
fn a_low_shelf_settles_at_its_gain_and_halves_it_at_the_corner() {
    let far_below = response(BandKind::LowShelf, 1_000.0, 6.0, 1.0, 100.0);
    assert!(
        (far_below - 6.0).abs() < 0.3,
        "far below the corner a low shelf should be worth its own gain, measured {far_below}"
    );
    let at_corner = response(BandKind::LowShelf, 1_000.0, 6.0, 1.0, 1_000.0);
    assert!(
        (at_corner - 3.0).abs() < 1.0,
        "at the corner a low shelf should be about half its gain, measured {at_corner}"
    );
    let far_above = response(BandKind::LowShelf, 1_000.0, 6.0, 1.0, 10_000.0);
    assert!(
        far_above.abs() < 0.3,
        "well above the corner a low shelf should leave the signal alone, measured {far_above}"
    );
}

#[test]
fn a_high_shelf_mirrors_the_low_shelf_around_its_corner() {
    let far_above = response(BandKind::HighShelf, 1_000.0, 6.0, 1.0, 10_000.0);
    assert!(
        (far_above - 6.0).abs() < 0.3,
        "far above the corner a high shelf should be worth its own gain, measured {far_above}"
    );
    let at_corner = response(BandKind::HighShelf, 1_000.0, 6.0, 1.0, 1_000.0);
    assert!(
        (at_corner - 3.0).abs() < 1.0,
        "at the corner a high shelf should be about half its gain, measured {at_corner}"
    );
    let far_below = response(BandKind::HighShelf, 1_000.0, 6.0, 1.0, 100.0);
    assert!(
        far_below.abs() < 0.3,
        "well below the corner a high shelf should leave the signal alone, measured {far_below}"
    );
}

/// The brief's own example: "a 2nd-order low-pass is -3 dB at the cutoff for Q=0.707".
#[test]
fn a_low_pass_is_three_db_down_at_its_cutoff_at_the_butterworth_q() {
    let at_cutoff = response(BandKind::LowPass, 1_000.0, 0.0, 0.707, 1_000.0);
    assert!(
        (at_cutoff + 3.0).abs() < 0.2,
        "a Q=0.707 low-pass should be -3 dB at its own cutoff, measured {at_cutoff}"
    );
    let well_below = response(BandKind::LowPass, 1_000.0, 0.0, 0.707, 100.0);
    assert!(
        well_below.abs() < 0.2,
        "well below the cutoff a low-pass should pass the signal, measured {well_below}"
    );
    let well_above = response(BandKind::LowPass, 1_000.0, 0.0, 0.707, 10_000.0);
    assert!(
        well_above < -25.0,
        "two octaves above the cutoff a 2nd-order low-pass should be well attenuated, \
         measured {well_above}"
    );
}

#[test]
fn a_high_pass_mirrors_the_low_pass_around_its_cutoff() {
    let at_cutoff = response(BandKind::HighPass, 1_000.0, 0.0, 0.707, 1_000.0);
    assert!(
        (at_cutoff + 3.0).abs() < 0.2,
        "a Q=0.707 high-pass should be -3 dB at its own cutoff, measured {at_cutoff}"
    );
    let well_above = response(BandKind::HighPass, 1_000.0, 0.0, 0.707, 10_000.0);
    assert!(
        well_above.abs() < 0.2,
        "well above the cutoff a high-pass should pass the signal, measured {well_above}"
    );
    let well_below = response(BandKind::HighPass, 1_000.0, 0.0, 0.707, 100.0);
    assert!(
        well_below < -25.0,
        "two octaves below the cutoff a 2nd-order high-pass should be well attenuated, \
         measured {well_below}"
    );
}

/// Gain is not read at all for a low/high-pass: the brief's "low/high-pass ignore gain".
#[test]
fn gain_does_nothing_on_a_low_or_high_pass() {
    for kind in [BandKind::LowPass, BandKind::HighPass] {
        let low_gain = design(&spec(kind, 1_000.0, -15.0, 0.9), RATE).unwrap();
        let high_gain = design(&spec(kind, 1_000.0, 15.0, 0.9), RATE).unwrap();
        assert_eq!(low_gain, high_gain, "{kind:?} changed with gain");
    }
}

#[test]
fn a_flat_peak_or_shelf_is_dropped_rather_than_designed() {
    for kind in [BandKind::Peak, BandKind::LowShelf, BandKind::HighShelf] {
        assert!(
            design(&spec(kind, 1_000.0, 0.0, 1.41), RATE).is_none(),
            "{kind:?}"
        );
        assert!(
            design(&spec(kind, 1_000.0, f32::NAN, 1.41), RATE).is_none(),
            "{kind:?} with NaN gain"
        );
    }
}

/// A low-pass or high-pass has no gain to be flat about — it always does something.
#[test]
fn a_low_or_high_pass_is_never_flat() {
    for kind in [BandKind::LowPass, BandKind::HighPass] {
        assert!(
            design(&spec(kind, 1_000.0, 0.0, 0.707), RATE).is_some(),
            "{kind:?}"
        );
    }
}

#[test]
fn every_kind_is_dropped_at_or_above_nyquist() {
    for kind in BandKind::ALL {
        assert!(
            design(&spec(kind, 16_000.0, 6.0, 1.41), 44_100).is_some(),
            "{kind:?} at 16 kHz has to work at CD rate"
        );
        assert!(
            design(&spec(kind, 16_000.0, 6.0, 1.41), 32_000).is_none(),
            "{kind:?}: 16 kHz is Nyquist at 32 kHz"
        );
    }
}

#[test]
fn an_unusable_frequency_or_q_is_dropped_rather_than_producing_nan_or_infinity() {
    for kind in BandKind::ALL {
        assert!(
            design(&spec(kind, 0.0, 6.0, 1.41), RATE).is_none(),
            "{kind:?} 0 Hz"
        );
        assert!(
            design(&spec(kind, 1_000.0, 6.0, 0.0), RATE).is_none(),
            "{kind:?} zero Q"
        );
        assert!(
            design(&spec(kind, 1_000.0, 6.0, -1.0), RATE).is_none(),
            "{kind:?} negative Q"
        );
        assert!(
            design(&spec(kind, f32::NAN, 6.0, 1.41), RATE).is_none(),
            "{kind:?} NaN frequency"
        );
    }
    assert!(design(&spec(BandKind::Peak, 1_000.0, 6.0, 1.41), 0).is_none());
}

/// A slope (`q`) and gain combination the cookbook formula was never written for must
/// still come out finite rather than NaN — see `shelf_alpha`'s clamp.
#[test]
fn an_extreme_shelf_slope_and_gain_combination_stays_finite() {
    for kind in [BandKind::LowShelf, BandKind::HighShelf] {
        for q in [0.1f32, 10.0] {
            for gain in [-15.0f32, 15.0] {
                let coefficients = design(&spec(kind, 1_000.0, gain, q), RATE);
                if let Some(coefficients) = coefficients {
                    assert!(
                        coefficients.iter().all(|c| c.is_finite()),
                        "{kind:?} q={q} gain={gain} produced {coefficients:?}"
                    );
                }
            }
        }
    }
}
