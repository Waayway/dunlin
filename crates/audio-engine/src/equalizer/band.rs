use crate::biquad::Biquad;

/// One peaking ("bell") band: a centre frequency, how far it is turned up or down, and how
/// wide it is.
///
/// The band list is handed in rather than fixed here, so this crate has no opinion about
/// how many bands there are or where they sit — the ten ISO octave centres are
/// `app_core::EQ_BAND_CENTRES_HZ`, and a test can design a single band at 1 kHz and
/// measure it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqBand {
    pub frequency_hz: f32,
    pub gain_db: f32,
    /// The usual Q: the ratio of the centre frequency to the -3 dB bandwidth. Higher is
    /// narrower.
    pub q: f32,
}

/// How close to Nyquist a band's centre may sit before it is dropped. A peaking filter
/// designed at or above Nyquist degenerates (its `sin(w0)` goes to zero, so the section
/// becomes a pass-through with wasted arithmetic); dropping it is the same answer, said
/// once and on purpose. 0.45 keeps the 16 kHz band alive from 36 kHz up, so it works at
/// every rate TIDAL streams.
const MAX_CENTRE_FRACTION: f64 = 0.45;

/// A gain this small is "no change": a curve of ±12 whole dB cannot produce it, and
/// treating it as zero is what lets a band be dropped rather than run as a no-op.
const FLAT_EPSILON: f32 = 1e-4;

impl EqBand {
    pub fn new(frequency_hz: f32, gain_db: f32, q: f32) -> Self {
        Self {
            frequency_hz,
            gain_db,
            q,
        }
    }

    /// Whether this band would change the signal at all. A non-finite gain counts as flat
    /// rather than as an error: a NaN must never reach a filter's state, where it would
    /// stay for the rest of the track.
    pub fn is_flat(&self) -> bool {
        !self.gain_db.is_finite() || self.gain_db.abs() < FLAT_EPSILON
    }

    /// The RBJ cookbook peaking-EQ coefficients, normalised by `a0`, as
    /// `[b0, b1, b2, a1, a2]`.
    ///
    /// `None` when the band does nothing at this sample rate: a flat gain, a centre at or
    /// too near Nyquist, or an unusable frequency/Q/rate. At the centre the magnitude is
    /// exactly `10^(gain_db/20)`, which is what the "+6 dB band measures +6 dB" test
    /// checks.
    pub(crate) fn coefficients(&self, sample_rate: u32) -> Option<[f64; 5]> {
        if self.is_flat() || sample_rate == 0 {
            return None;
        }
        let frequency = self.frequency_hz as f64;
        let rate = sample_rate as f64;
        if !frequency.is_finite() || frequency <= 0.0 || frequency > rate * MAX_CENTRE_FRACTION {
            return None;
        }
        let q = self.q as f64;
        if !q.is_finite() || q <= 0.0 {
            return None;
        }

        // A = sqrt of the linear gain: a peaking section's centre magnitude is A².
        let amplitude = 10f64.powf(self.gain_db as f64 / 40.0);
        let w0 = std::f64::consts::TAU * frequency / rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);

        let b0 = 1.0 + alpha * amplitude;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * amplitude;
        let a0 = 1.0 + alpha / amplitude;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / amplitude;
        if a0 == 0.0 {
            return None;
        }
        Some([b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0])
    }

    /// This band as a filter section, or `None` when it does nothing at this rate.
    pub(crate) fn biquad(&self, sample_rate: u32) -> Option<Biquad> {
        let [b0, b1, b2, a1, a2] = self.coefficients(sample_rate)?;
        Some(Biquad::new(b0, b1, b2, a1, a2))
    }

    /// This band's magnitude response at `frequency_hz`, in dB. 0 dB for a band that was
    /// dropped, so a caller summing a curve's bands does not have to special-case them.
    pub(crate) fn magnitude_db(&self, frequency_hz: f32, sample_rate: u32) -> f64 {
        match self.coefficients(sample_rate) {
            Some(coefficients) => {
                magnitude_db(&coefficients, frequency_hz as f64, sample_rate as f64)
            }
            None => 0.0,
        }
    }
}

/// `20·log10|H(e^{jw})|` of one normalised section at `frequency` Hz.
///
/// `H(z) = (b0 + b1 z⁻¹ + b2 z⁻²) / (1 + a1 z⁻¹ + a2 z⁻²)` evaluated on the unit circle,
/// which is cheaper and more honest than pushing a sine through the filter and waiting
/// for it to settle — and it is what lets the headroom be known before a sample is
/// touched.
fn magnitude_db(coefficients: &[f64; 5], frequency: f64, sample_rate: f64) -> f64 {
    let [b0, b1, b2, a1, a2] = *coefficients;
    let w = std::f64::consts::TAU * frequency / sample_rate;
    let (sin_w, cos_w) = w.sin_cos();
    let (sin_2w, cos_2w) = (2.0 * w).sin_cos();
    let numerator = (b0 + b1 * cos_w + b2 * cos_2w).hypot(-(b1 * sin_w + b2 * sin_2w));
    let denominator = (1.0 + a1 * cos_w + a2 * cos_2w).hypot(-(a1 * sin_w + a2 * sin_2w));
    if denominator == 0.0 {
        return 0.0;
    }
    20.0 * (numerator / denominator).log10()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    #[test]
    fn a_band_that_does_nothing_has_no_filter_at_all() {
        for band in [
            EqBand::new(1_000.0, 0.0, 1.41),
            EqBand::new(1_000.0, f32::NAN, 1.41),
            EqBand::new(0.0, 6.0, 1.41),
            EqBand::new(1_000.0, 6.0, 0.0),
        ] {
            assert!(band.coefficients(RATE).is_none(), "{band:?}");
            assert!(band.biquad(RATE).is_none(), "{band:?}");
            assert_eq!(band.magnitude_db(1_000.0, RATE), 0.0, "{band:?}");
        }
        assert!(EqBand::new(1_000.0, 6.0, 1.41).coefficients(0).is_none());
    }

    /// The whole point of a peaking band: at its centre it is worth exactly what it says.
    #[test]
    fn a_band_measures_its_own_gain_at_its_centre() {
        for gain in [-12.0, -6.0, -1.0, 1.0, 6.0, 12.0] {
            let band = EqBand::new(1_000.0, gain, 1.41);
            let measured = band.magnitude_db(1_000.0, RATE);
            assert!(
                (measured - gain as f64).abs() < 0.01,
                "{gain} dB at 1 kHz measured {measured}"
            );
        }
    }

    /// One octave either side of the centre a Q of 1.41 is well down from the peak but
    /// still doing something, and far away the band leaves the signal alone — which is
    /// what makes the ten octave bands meet instead of piling up into one broad tilt.
    #[test]
    fn a_band_is_about_one_octave_wide_and_does_nothing_far_away() {
        let band = EqBand::new(1_000.0, 12.0, 1.41);
        for frequency in [500.0, 2_000.0] {
            let measured = band.magnitude_db(frequency, RATE);
            assert!(
                (2.0..9.5).contains(&measured),
                "{frequency} Hz measured {measured}, wanted well below the 12 dB peak \
                 but not nothing"
            );
        }
        assert!(band.magnitude_db(20.0, RATE).abs() < 0.2);
        assert!(band.magnitude_db(20_000.0, RATE).abs() < 0.5);
    }

    #[test]
    fn a_band_at_or_above_nyquist_is_dropped_rather_than_designed() {
        let top = EqBand::new(16_000.0, 6.0, 1.41);
        assert!(
            top.coefficients(44_100).is_some(),
            "16 kHz has to work at CD rate"
        );
        assert!(
            top.coefficients(32_000).is_none(),
            "16 kHz is Nyquist at 32 kHz: there is nothing to boost"
        );
        assert!(top.coefficients(8_000).is_none());
    }

    /// A cut is the mirror of a boost, which is what keeps a curve and its inverse
    /// cancelling rather than drifting.
    #[test]
    fn a_cut_is_the_mirror_of_the_matching_boost() {
        let up = EqBand::new(250.0, 6.0, 1.41);
        let down = EqBand::new(250.0, -6.0, 1.41);
        for frequency in [60.0, 125.0, 250.0, 500.0, 2_000.0] {
            let sum = up.magnitude_db(frequency, RATE) + down.magnitude_db(frequency, RATE);
            assert!(sum.abs() < 0.2, "{frequency} Hz does not cancel: {sum}");
        }
    }
}
