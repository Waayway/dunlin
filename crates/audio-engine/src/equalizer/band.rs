pub use eq_design::BandKind;

use crate::biquad::Biquad;

/// One band of the equalizer: which shape, where, how far, how wide, and whether it is
/// in effect at all.
///
/// The band list is handed in rather than fixed here, so this crate has no opinion about
/// how many bands there are or where they sit — the settings page's points are
/// `app_core::EqPoint`s, and a test can design a single band at 1 kHz and measure it.
/// The coefficient math itself lives in `eq_design`, shared with `app_core`'s response
/// curve, so this struct is only the data a band needs plus the "should this even be
/// built" questions ([`EqBand::is_flat`]) that are specific to driving a live filter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqBand {
    pub kind: BandKind,
    pub frequency_hz: f32,
    pub gain_db: f32,
    /// For [`BandKind::Peak`], the usual Q: the ratio of the centre frequency to the -3
    /// dB bandwidth. For [`BandKind::LowShelf`]/[`BandKind::HighShelf`] it is read as
    /// the cookbook's shelf slope instead — see `eq_design::design`. For
    /// [`BandKind::LowPass`]/[`BandKind::HighPass`] it is the resonance at the corner
    /// (0.707 is flattest). Higher is narrower/steeper on every kind.
    pub q: f32,
    /// Whether this band is in effect. A disabled band is kept in the list rather than
    /// removed, so a track with a band turned off and on again never loses its numbers.
    pub enabled: bool,
}

/// A gain this small is "no change" for a kind that reads gain at all: a curve of ±15
/// whole dB cannot produce it, and treating it as zero is what lets a band be dropped
/// rather than run as a no-op.
const FLAT_EPSILON: f32 = 1e-4;

impl EqBand {
    /// A peaking ("bell") band, enabled.
    pub fn new(frequency_hz: f32, gain_db: f32, q: f32) -> Self {
        Self::peak(frequency_hz, gain_db, q)
    }

    pub fn peak(frequency_hz: f32, gain_db: f32, q: f32) -> Self {
        Self::of_kind(BandKind::Peak, frequency_hz, gain_db, q)
    }

    pub fn low_shelf(frequency_hz: f32, gain_db: f32, q: f32) -> Self {
        Self::of_kind(BandKind::LowShelf, frequency_hz, gain_db, q)
    }

    pub fn high_shelf(frequency_hz: f32, gain_db: f32, q: f32) -> Self {
        Self::of_kind(BandKind::HighShelf, frequency_hz, gain_db, q)
    }

    /// A low-pass has no gain to give; see [`BandKind::uses_gain`].
    pub fn low_pass(frequency_hz: f32, q: f32) -> Self {
        Self::of_kind(BandKind::LowPass, frequency_hz, 0.0, q)
    }

    /// A high-pass has no gain to give; see [`BandKind::uses_gain`].
    pub fn high_pass(frequency_hz: f32, q: f32) -> Self {
        Self::of_kind(BandKind::HighPass, frequency_hz, 0.0, q)
    }

    fn of_kind(kind: BandKind, frequency_hz: f32, gain_db: f32, q: f32) -> Self {
        Self {
            kind,
            frequency_hz,
            gain_db,
            q,
            enabled: true,
        }
    }

    /// Whether this band would change the signal at all. Disabled is flat on every
    /// kind; a peak or shelf is also flat at a non-finite or negligible gain (a NaN
    /// gain counts as flat rather than as an error, so it can never reach a filter's
    /// state, where it would stay for the rest of the track). A low-pass or high-pass
    /// has no gain to be flat about, so an enabled one is never flat.
    pub fn is_flat(&self) -> bool {
        if !self.enabled {
            return true;
        }
        self.kind.uses_gain() && (!self.gain_db.is_finite() || self.gain_db.abs() < FLAT_EPSILON)
    }

    fn spec(&self) -> eq_design::BandSpec {
        eq_design::BandSpec {
            kind: self.kind,
            frequency_hz: self.frequency_hz,
            gain_db: self.gain_db,
            q: self.q,
        }
    }

    /// This band's coefficients at `sample_rate`, normalised by `a0`, as
    /// `[b0, b1, b2, a1, a2]` — `None` when the band does nothing here (see
    /// [`EqBand::is_flat`] and `eq_design::design`).
    pub(crate) fn coefficients(&self, sample_rate: u32) -> Option<[f64; 5]> {
        if self.is_flat() {
            return None;
        }
        eq_design::design(&self.spec(), sample_rate)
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
                eq_design::magnitude_db(&coefficients, frequency_hz as f64, sample_rate as f64)
            }
            None => 0.0,
        }
    }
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
            EqBand {
                enabled: false,
                ..EqBand::new(1_000.0, 6.0, 1.41)
            },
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
    /// what makes a set of octave-spaced bands meet instead of piling up on each other.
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

    /// A disabled band is still carried in the list (so re-enabling it does not lose its
    /// numbers) but never designed.
    #[test]
    fn a_disabled_band_is_flat_whatever_its_numbers() {
        let band = EqBand {
            enabled: false,
            ..EqBand::low_pass(8_000.0, 0.707)
        };
        assert!(band.is_flat());
        assert!(band.coefficients(RATE).is_none());
    }

    /// A low-pass has no gain to be flat about: an enabled one always does something.
    #[test]
    fn a_low_pass_is_never_flat_while_enabled() {
        assert!(!EqBand::low_pass(8_000.0, 0.707).is_flat());
        assert!(!EqBand::high_pass(200.0, 0.707).is_flat());
    }

    #[test]
    fn a_low_pass_is_three_db_down_at_its_cutoff() {
        let band = EqBand::low_pass(1_000.0, 0.707);
        let at_cutoff = band.magnitude_db(1_000.0, RATE);
        assert!((at_cutoff + 3.0).abs() < 0.2, "measured {at_cutoff}");
    }

    #[test]
    fn a_shelf_settles_at_its_gain_away_from_its_corner() {
        let shelf = EqBand::low_shelf(1_000.0, 6.0, 1.0);
        let far_below = shelf.magnitude_db(100.0, RATE);
        assert!((far_below - 6.0).abs() < 0.3, "measured {far_below}");
        let far_above = shelf.magnitude_db(10_000.0, RATE);
        assert!(far_above.abs() < 0.3, "measured {far_above}");
    }
}
