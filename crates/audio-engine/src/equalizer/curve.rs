use super::band::EqBand;

/// Extra attenuation on top of what the curve's own peak needs, in dB.
///
/// The peak below is a *steady-state* figure: a sine held at the worst frequency. The
/// start of a note is not steady state — a filter's step response overshoots its settled
/// value — so one more dB is kept back. It costs an inaudible amount of level and it is
/// the difference between "no sample over full scale" being a calculation and being a
/// hope.
pub const HEADROOM_MARGIN_DB: f64 = 1.0;

/// How many frequencies the peak search looks at. Log-spaced over the audible band, plus
/// every band centre, which is where a single band's own peak is. Dense enough that two
/// neighbouring bands' overlap cannot hide between two grid points (at 512 points a
/// decade is 170 of them), and cheap enough to redo whenever the user clicks a −/+.
const GRID_POINTS: usize = 512;
const GRID_LOW_HZ: f64 = 10.0;

/// The whole equalizer curve: the bands that are not flat, in band order.
///
/// Dropping flat bands when the curve is built is what makes [`EqCurve::is_flat`] — and
/// so the engine's bypass — a question about the list rather than about every gain, and
/// it keeps the per-sample cost proportional to how many bands were actually moved.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EqCurve {
    bands: Vec<EqBand>,
}

impl EqCurve {
    /// Keeps the bands that do something; a band that does nothing at *some* rates (a
    /// 16 kHz centre at 32 kHz) is still kept here and dropped when the filters are built,
    /// because the rate is not known yet.
    pub fn new(bands: impl IntoIterator<Item = EqBand>) -> Self {
        Self {
            bands: bands.into_iter().filter(|band| !band.is_flat()).collect(),
        }
    }

    /// No band moved: the engine passes its samples through untouched.
    pub fn flat() -> Self {
        Self::default()
    }

    pub fn is_flat(&self) -> bool {
        self.bands.is_empty()
    }

    pub fn bands(&self) -> &[EqBand] {
        &self.bands
    }

    /// The curve's combined magnitude response at `frequency_hz`, in dB — the sum of its
    /// bands' responses, because cascaded filters multiply (and dB add).
    pub(crate) fn magnitude_db(&self, frequency_hz: f32, sample_rate: u32) -> f64 {
        self.bands
            .iter()
            .map(|band| band.magnitude_db(frequency_hz, sample_rate))
            .sum()
    }

    /// The loudest the curve gets anywhere in the audible band, in dB, never below 0.
    ///
    /// Computed rather than guessed from the largest band gain: two neighbouring bands
    /// turned up overlap, so the pair is worth more between them than either is on its
    /// own, and that sum is exactly what would clip.
    pub(crate) fn peak_gain_db(&self, sample_rate: u32) -> f64 {
        if self.is_flat() || sample_rate == 0 {
            return 0.0;
        }
        let top = sample_rate as f64 * 0.49;
        if top <= GRID_LOW_HZ {
            return 0.0;
        }
        let ratio = (top / GRID_LOW_HZ).powf(1.0 / (GRID_POINTS - 1) as f64);
        let mut peak: f64 = 0.0;
        let grid = (0..GRID_POINTS).map(|step| GRID_LOW_HZ * ratio.powi(step as i32));
        let centres = self.bands.iter().map(|band| band.frequency_hz as f64);
        for frequency in grid.chain(centres) {
            let response = self.magnitude_db(frequency as f32, sample_rate);
            if response > peak {
                peak = response;
            }
        }
        peak
    }

    /// The attenuation to apply with this curve so the output cannot exceed full scale:
    /// `-(peak + margin)` dB, or 0 dB for a curve that only cuts (where there is nothing
    /// to protect against and turning the track down further would be rude).
    pub(crate) fn headroom_db(&self, sample_rate: u32) -> f64 {
        let peak = self.peak_gain_db(sample_rate);
        if peak > 0.0 {
            -(peak + HEADROOM_MARGIN_DB)
        } else {
            0.0
        }
    }

    /// [`EqCurve::headroom_db`] as the linear multiplier the stage applies.
    pub(crate) fn headroom_scale(&self, sample_rate: u32) -> f64 {
        10f64.powf(self.headroom_db(sample_rate) / 20.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;
    const Q: f32 = 1.41;

    fn one_band(frequency_hz: f32, gain_db: f32) -> EqCurve {
        EqCurve::new([EqBand::new(frequency_hz, gain_db, Q)])
    }

    #[test]
    fn a_curve_of_flat_bands_is_flat_and_needs_no_headroom() {
        let curve = EqCurve::new([
            EqBand::new(1_000.0, 0.0, Q),
            EqBand::new(2_000.0, 0.0, Q),
            EqBand::new(4_000.0, f32::NAN, Q),
        ]);
        assert!(curve.is_flat());
        assert!(curve.bands().is_empty());
        assert_eq!(curve.headroom_db(RATE), 0.0);
        assert_eq!(curve.headroom_scale(RATE), 1.0);
        assert_eq!(EqCurve::flat(), curve);
    }

    #[test]
    fn only_the_bands_that_were_moved_are_kept() {
        let curve = EqCurve::new([
            EqBand::new(125.0, 3.0, Q),
            EqBand::new(250.0, 0.0, Q),
            EqBand::new(500.0, -3.0, Q),
        ]);
        assert_eq!(curve.bands().len(), 2);
        assert!(!curve.is_flat());
    }

    #[test]
    fn the_peak_of_one_band_is_its_own_gain() {
        let peak = one_band(1_000.0, 6.0).peak_gain_db(RATE);
        assert!((peak - 6.0).abs() < 0.1, "peak was {peak}");
    }

    /// The reason the peak is searched for rather than read off the largest gain: two
    /// neighbouring bands overlap, so the curve is worth more than either band alone.
    #[test]
    fn two_neighbouring_boosts_peak_higher_than_either_of_them() {
        let curve = EqCurve::new([EqBand::new(1_000.0, 6.0, Q), EqBand::new(2_000.0, 6.0, Q)]);
        let peak = curve.peak_gain_db(RATE);
        assert!(peak > 6.5, "the overlap has to show up: {peak}");
        assert!(peak < 12.0, "two 6 dB bands cannot be worth 12: {peak}");
        assert!(
            curve.headroom_db(RATE) < -(peak),
            "headroom covers the peak"
        );
    }

    #[test]
    fn a_curve_that_only_cuts_keeps_its_level() {
        let curve = EqCurve::new([EqBand::new(63.0, -6.0, Q), EqBand::new(8_000.0, -12.0, Q)]);
        assert_eq!(curve.peak_gain_db(RATE), 0.0);
        assert_eq!(
            curve.headroom_db(RATE),
            0.0,
            "nothing is boosted, so nothing may be turned down"
        );
    }

    /// Headroom plus the curve's own peak has to leave the output under full scale, with
    /// the margin to spare — the calculation behind the engine's full-scale test.
    #[test]
    fn headroom_leaves_the_peak_below_full_scale() {
        for gains in [
            vec![12.0, 12.0, 12.0, 12.0, 12.0, 12.0, 12.0, 12.0, 12.0, 12.0],
            vec![6.0, 5.0, 3.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            vec![5.0, 4.0, 1.0, -2.0, -2.0, -1.0, 2.0, 4.0, 5.0, 4.0],
        ] {
            let curve = EqCurve::new(
                app_core_centres()
                    .into_iter()
                    .zip(gains)
                    .map(|(frequency, gain)| EqBand::new(frequency, gain, Q)),
            );
            let total = curve.peak_gain_db(RATE) + curve.headroom_db(RATE);
            assert!(
                (total + HEADROOM_MARGIN_DB).abs() < 1e-9,
                "the curve's loudest point ends up at {total} dB"
            );
        }
    }

    /// The ten centres this crate is actually driven with, written out here so the curve's
    /// tests do not need a dependency on `app-core`.
    fn app_core_centres() -> Vec<f32> {
        vec![
            31.5, 63.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
        ]
    }
}
