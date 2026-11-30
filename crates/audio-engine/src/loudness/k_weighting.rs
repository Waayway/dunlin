use super::biquad::Biquad;

/// The K-weighting pre-filter of ITU-R BS.1770-4: a high-shelf ("stage 1", roughly
/// +4 dB above 2 kHz, standing in for the head's acoustic response) followed by a
/// second-order high-pass ("stage 2", the RLB curve that throws away rumble).
///
/// The standard tabulates its coefficients at 48 kHz only. They are derived here from the
/// analogue prototype instead — shelf at `f0 = 1681.97 Hz`, `Q = 0.70718`, `G = 4 dB`;
/// high-pass at `f0 = 38.135 Hz`, `Q = 0.50033` — so a 44.1, 96 or 192 kHz track is
/// weighted by the same curve rather than by 48 kHz coefficients applied at the wrong
/// rate. At 48 kHz the derivation reproduces the published table to six decimals, which
/// is what `tests::the_coefficients_match_the_published_48khz_table` pins down.
pub(super) struct KWeighting {
    shelf: Biquad,
    high_pass: Biquad,
}

/// Shelf centre frequency, quality and gain (dB) — BS.1770-4's stage 1.
const SHELF_F0: f64 = 1681.974450955533;
const SHELF_Q: f64 = 0.7071752369554196;
const SHELF_GAIN_DB: f64 = 3.999843853973347;
/// The exponent that relates the shelf's mid-band gain to its high-frequency gain.
const SHELF_VB_EXPONENT: f64 = 0.4996667741545416;

/// RLB high-pass corner and quality — BS.1770-4's stage 2.
const HIGH_PASS_F0: f64 = 38.13547087602444;
const HIGH_PASS_Q: f64 = 0.5003270373238773;

impl KWeighting {
    pub(super) fn new(sample_rate: u32) -> Self {
        let rate = sample_rate.max(1) as f64;
        Self {
            shelf: shelf(rate),
            high_pass: high_pass(rate),
        }
    }

    /// One sample of one channel, weighted. State is per channel, so a meter keeps one
    /// of these per channel rather than sharing a single filter.
    pub(super) fn process(&mut self, sample: f32) -> f64 {
        self.high_pass.process(self.shelf.process(sample as f64))
    }
}

fn shelf(rate: f64) -> Biquad {
    let k = (std::f64::consts::PI * SHELF_F0 / rate).tan();
    let k2 = k * k;
    let vh = 10f64.powf(SHELF_GAIN_DB / 20.0);
    let vb = vh.powf(SHELF_VB_EXPONENT);
    let shoulder = k / SHELF_Q;
    let a0 = 1.0 + shoulder + k2;
    Biquad::new(
        (vh + vb * shoulder + k2) / a0,
        2.0 * (k2 - vh) / a0,
        (vh - vb * shoulder + k2) / a0,
        2.0 * (k2 - 1.0) / a0,
        (1.0 - shoulder + k2) / a0,
    )
}

fn high_pass(rate: f64) -> Biquad {
    let k = (std::f64::consts::PI * HIGH_PASS_F0 / rate).tan();
    let k2 = k * k;
    let shoulder = k / HIGH_PASS_Q;
    let a0 = 1.0 + shoulder + k2;
    // The numerator is the plain `1, -2, 1` of a unity-gain high-pass: the RLB curve is
    // flat (0 dB) well above its corner, where all the music is.
    Biquad::new(
        1.0,
        -2.0,
        1.0,
        2.0 * (k2 - 1.0) / a0,
        (1.0 - shoulder + k2) / a0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The power gain of the whole weighting at `frequency`, measured rather than
    /// derived: a long sine in, mean square out.
    fn power_gain(frequency: f64, rate: u32) -> f64 {
        let mut filter = KWeighting::new(rate);
        let frames = rate as usize * 2;
        let mut sum = 0.0;
        for n in 0..frames {
            let phase = std::f64::consts::TAU * frequency * n as f64 / rate as f64;
            let weighted = filter.process(phase.sin() as f32);
            // The first half is thrown away: the high-pass takes a moment to settle.
            if n >= frames / 2 {
                sum += weighted * weighted;
            }
        }
        // Mean square of the input sine is 0.5, so the ratio is the power gain.
        (sum / (frames / 2) as f64) / 0.5
    }

    /// BS.1770-4 tables 1 and 2, at the one rate the standard spells out.
    #[test]
    fn the_coefficients_match_the_published_48khz_table() {
        let published = |derived: [f64; 5], table: [f64; 5], what: &str| {
            for (index, (got, want)) in derived.iter().zip(table).enumerate() {
                assert!(
                    (got - want).abs() < 1e-6,
                    "{what} coefficient {index}: {got} is not {want}"
                );
            }
        };
        published(
            shelf(48_000.0).coefficients(),
            [
                1.53512485958697,
                -2.69169618940638,
                1.19839281085285,
                -1.69065929318241,
                0.73248077421585,
            ],
            "shelf",
        );
        published(
            high_pass(48_000.0).coefficients(),
            [1.0, -2.0, 1.0, -1.99004745483398, 0.99007225036621],
            "high-pass",
        );
    }

    /// The whole point of the curve: +0.691 dB at 1 kHz, which is what the `-0.691`
    /// offset in the loudness formula cancels out.
    #[test]
    fn one_kilohertz_is_weighted_by_the_offset_the_standard_cancels() {
        for rate in [44_100, 48_000, 96_000] {
            let db = 10.0 * power_gain(997.0, rate).log10();
            assert!(
                (db - 0.691).abs() < 0.05,
                "{rate} Hz weighted 997 Hz by {db} dB"
            );
        }
    }

    /// The two ends of the published curve: about -13 dB at 20 Hz (the RLB high-pass is
    /// a gentle second-order corner at 38 Hz, an octave up, not a brick wall) and about
    /// +4 dB on the shelf.
    #[test]
    fn rumble_is_rejected_and_treble_is_lifted() {
        let low = 10.0 * power_gain(20.0, 48_000).log10();
        assert!(
            (low + 13.3).abs() < 0.5,
            "20 Hz should sit near -13 dB, got {low} dB"
        );
        let high = 10.0 * power_gain(8_000.0, 48_000).log10();
        assert!(
            (high - 4.0).abs() < 0.5,
            "8 kHz should sit on the shelf, got {high} dB"
        );
    }
}
