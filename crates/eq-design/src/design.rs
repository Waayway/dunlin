use crate::{BandKind, BandSpec};

/// How close to Nyquist a band's frequency may sit before it is dropped. A section
/// designed at or above Nyquist degenerates (its `sin(w0)` goes to zero, so a peaking or
/// shelving section becomes a pass-through with wasted arithmetic, and a low/high-pass
/// becomes a near all-or-nothing filter nobody asked for); dropping it is the same
/// answer, said once and on purpose. 0.45 keeps a band usable from a little over twice
/// its own frequency up, so a 16 kHz band stays alive down to 36 kHz.
pub const MAX_FREQUENCY_FRACTION: f64 = 0.45;

/// A gain this small is "no change" for a kind that reads gain at all: a curve of ±15
/// whole dB cannot produce it, and treating it as zero is what lets a band be dropped
/// rather than designed as a no-op section.
const FLAT_EPSILON: f32 = 1e-4;

/// The RBJ "Audio EQ Cookbook" coefficients for `spec` at `sample_rate`, normalised by
/// `a0`, as `[b0, b1, b2, a1, a2]`.
///
/// `None` when the band would do nothing at this rate: a peak or shelf with negligible
/// gain, a frequency at or too near Nyquist, or an unusable frequency/Q/rate. A
/// low-pass or high-pass is never dropped for its gain — [`BandKind::uses_gain`] is
/// false for both, so the value is not even read — only for its frequency and Q.
///
/// Every coefficient is checked finite before it is returned, so a combination of
/// gain, Q and sample rate that would otherwise divide out to infinity or NaN is
/// reported as "nothing to design" instead of reaching a filter's state.
pub fn design(spec: &BandSpec, sample_rate: u32) -> Option<[f64; 5]> {
    if spec.kind.uses_gain() && (!spec.gain_db.is_finite() || spec.gain_db.abs() < FLAT_EPSILON) {
        return None;
    }
    if sample_rate == 0 {
        return None;
    }
    let frequency = spec.frequency_hz as f64;
    let rate = sample_rate as f64;
    if !frequency.is_finite() || frequency <= 0.0 || frequency > rate * MAX_FREQUENCY_FRACTION {
        return None;
    }
    let q = spec.q as f64;
    if !q.is_finite() || q <= 0.0 {
        return None;
    }
    let w0 = std::f64::consts::TAU * frequency / rate;
    let (sin_w0, cos_w0) = w0.sin_cos();
    let gain_db = spec.gain_db as f64;

    match spec.kind {
        BandKind::Peak => peak(gain_db, q, sin_w0, cos_w0),
        BandKind::LowShelf => low_shelf(gain_db, q, sin_w0, cos_w0),
        BandKind::HighShelf => high_shelf(gain_db, q, sin_w0, cos_w0),
        BandKind::LowPass => low_pass(q, sin_w0, cos_w0),
        BandKind::HighPass => high_pass(q, sin_w0, cos_w0),
    }
}

/// Divides every coefficient by `a0` and hands back `None` rather than a non-finite
/// result — the one gate every kind's formula goes through, so none of them has to
/// check for a degenerate `a0` or an overflowing ratio on its own.
fn normalize(b0: f64, b1: f64, b2: f64, a1: f64, a2: f64, a0: f64) -> Option<[f64; 5]> {
    if a0 == 0.0 || !a0.is_finite() {
        return None;
    }
    let coefficients = [b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0];
    if coefficients.iter().any(|c| !c.is_finite()) {
        return None;
    }
    Some(coefficients)
}

/// The peaking ("bell") EQ: at its centre the magnitude is exactly `10^(gain_db/20)`,
/// which is what the "a band measures its own gain at its centre" test checks.
fn peak(gain_db: f64, q: f64, sin_w0: f64, cos_w0: f64) -> Option<[f64; 5]> {
    // A = sqrt of the linear gain: a peaking section's centre magnitude is A².
    let amplitude = 10f64.powf(gain_db / 40.0);
    let alpha = sin_w0 / (2.0 * q);
    normalize(
        1.0 + alpha * amplitude,
        -2.0 * cos_w0,
        1.0 - alpha * amplitude,
        -2.0 * cos_w0,
        1.0 - alpha / amplitude,
        1.0 + alpha / amplitude,
    )
}

/// The cookbook's shelving `alpha`, shared by both shelf kinds. `slope` is the
/// cookbook's `S` (1.0 is its own suggested default — a transition with no overshoot);
/// here it is read straight from the band's `q`, so the same 0.1–10 slider that is a
/// bandwidth ratio on a peaking band is a slope on a shelf. The term under the root can
/// go negative for a slope and gain combination the cookbook was never written for
/// (this crate's Q range reaches further than S is usually driven); clamping it to zero
/// rather than taking the root of a negative number is what keeps that combination a
/// well-defined, merely abrupt shelf instead of a NaN.
fn shelf_alpha(amplitude: f64, slope: f64, sin_w0: f64) -> f64 {
    let term = (amplitude + 1.0 / amplitude) * (1.0 / slope - 1.0) + 2.0;
    sin_w0 / 2.0 * term.max(0.0).sqrt()
}

/// Settles at `gain_db` below `frequency_hz`, 0 dB above it.
fn low_shelf(gain_db: f64, slope: f64, sin_w0: f64, cos_w0: f64) -> Option<[f64; 5]> {
    let amplitude = 10f64.powf(gain_db / 40.0);
    let alpha = shelf_alpha(amplitude, slope, sin_w0);
    let two_sqrt_a_alpha = 2.0 * amplitude.sqrt() * alpha;
    normalize(
        amplitude * ((amplitude + 1.0) - (amplitude - 1.0) * cos_w0 + two_sqrt_a_alpha),
        2.0 * amplitude * ((amplitude - 1.0) - (amplitude + 1.0) * cos_w0),
        amplitude * ((amplitude + 1.0) - (amplitude - 1.0) * cos_w0 - two_sqrt_a_alpha),
        -2.0 * ((amplitude - 1.0) + (amplitude + 1.0) * cos_w0),
        (amplitude + 1.0) + (amplitude - 1.0) * cos_w0 - two_sqrt_a_alpha,
        (amplitude + 1.0) + (amplitude - 1.0) * cos_w0 + two_sqrt_a_alpha,
    )
}

/// Settles at `gain_db` above `frequency_hz`, 0 dB below it — [`low_shelf`] mirrored
/// around the corner.
fn high_shelf(gain_db: f64, slope: f64, sin_w0: f64, cos_w0: f64) -> Option<[f64; 5]> {
    let amplitude = 10f64.powf(gain_db / 40.0);
    let alpha = shelf_alpha(amplitude, slope, sin_w0);
    let two_sqrt_a_alpha = 2.0 * amplitude.sqrt() * alpha;
    normalize(
        amplitude * ((amplitude + 1.0) + (amplitude - 1.0) * cos_w0 + two_sqrt_a_alpha),
        -2.0 * amplitude * ((amplitude - 1.0) + (amplitude + 1.0) * cos_w0),
        amplitude * ((amplitude + 1.0) + (amplitude - 1.0) * cos_w0 - two_sqrt_a_alpha),
        2.0 * ((amplitude - 1.0) - (amplitude + 1.0) * cos_w0),
        (amplitude + 1.0) - (amplitude - 1.0) * cos_w0 - two_sqrt_a_alpha,
        (amplitude + 1.0) - (amplitude - 1.0) * cos_w0 + two_sqrt_a_alpha,
    )
}

/// A second-order Butterworth-family low-pass: `q` of 0.707 is flat up to the corner and
/// -3 dB there; higher peaks before the rolloff.
fn low_pass(q: f64, sin_w0: f64, cos_w0: f64) -> Option<[f64; 5]> {
    let alpha = sin_w0 / (2.0 * q);
    normalize(
        (1.0 - cos_w0) / 2.0,
        1.0 - cos_w0,
        (1.0 - cos_w0) / 2.0,
        -2.0 * cos_w0,
        1.0 - alpha,
        1.0 + alpha,
    )
}

/// [`low_pass`] mirrored around the corner.
fn high_pass(q: f64, sin_w0: f64, cos_w0: f64) -> Option<[f64; 5]> {
    let alpha = sin_w0 / (2.0 * q);
    normalize(
        (1.0 + cos_w0) / 2.0,
        -(1.0 + cos_w0),
        (1.0 + cos_w0) / 2.0,
        -2.0 * cos_w0,
        1.0 - alpha,
        1.0 + alpha,
    )
}
