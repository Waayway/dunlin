use super::curve::EqCurve;
use crate::biquad::Biquad;

/// The equalizer as the playback worker holds it: one cascade of sections per channel,
/// and the headroom this curve needs at this sample rate.
///
/// Per channel because a biquad's state is the last two samples it saw: sharing one chain
/// between left and right would feed each channel the other's history, which is audible
/// as a collapsed, phase-smeared stereo image. Built from a [`EqCurve`] for one
/// `(sample_rate, channels)` pair and thrown away when either changes — see
/// [`Equalizer::fits`].
pub struct Equalizer {
    sample_rate: u32,
    channels: u16,
    chains: Vec<Vec<Biquad>>,
    /// The automatic headroom and the user's pre-amp combined into one linear
    /// multiplier, applied before the filters — see [`Equalizer::combined_scale`].
    headroom: f64,
}

impl Equalizer {
    pub fn new(
        curve: &EqCurve,
        sample_rate: u32,
        channels: u16,
        preamp_db: f32,
        auto_headroom: bool,
    ) -> Self {
        let channels = channels.max(1);
        let sections: Vec<Biquad> = curve
            .bands()
            .iter()
            .filter_map(|band| band.biquad(sample_rate))
            .collect();
        let headroom = Self::combined_scale(
            curve,
            sample_rate,
            sections.is_empty(),
            preamp_db,
            auto_headroom,
        );
        Self {
            sample_rate,
            channels,
            chains: vec![sections; channels as usize],
            headroom,
        }
    }

    /// The automatic headroom (0 dB whenever `auto_headroom` is off, or the curve's
    /// every band fell off the top, or the curve only cuts) and the pre-amp, as one
    /// linear multiplier applied before the filters. A non-finite pre-amp is read as
    /// 0 dB rather than reaching the signal.
    fn combined_scale(
        curve: &EqCurve,
        sample_rate: u32,
        sections_empty: bool,
        preamp_db: f32,
        auto_headroom: bool,
    ) -> f64 {
        let headroom_scale = if auto_headroom && !sections_empty {
            curve.headroom_scale(sample_rate)
        } else {
            1.0
        };
        let preamp_scale = if preamp_db.is_finite() {
            10f64.powf(preamp_db as f64 / 20.0)
        } else {
            1.0
        };
        headroom_scale * preamp_scale
    }

    /// Whether this stage would leave the samples exactly as they are — the case the
    /// engine must not spend any arithmetic on, because "flat is bit-identical to bypass"
    /// is only true if nothing is multiplied at all. False whenever the pre-amp alone
    /// would still scale every sample, even with no band in the chain.
    pub fn is_bypass(&self) -> bool {
        self.headroom == 1.0 && self.chains.iter().all(|chain| chain.is_empty())
    }

    /// Rebuilds this stage's coefficients for `curve`/`preamp_db` at the sample rate it
    /// already runs at, without resetting any section's running state — see this
    /// crate's "Changing the curve while it plays" module docs. Bands are matched to
    /// the existing chain by position: a band whose parameters changed keeps its
    /// history and only its coefficients move; a band added past the old length starts
    /// fresh (there is no history to carry over); a band removed drops its slot.
    pub fn retune(&mut self, curve: &EqCurve, preamp_db: f32, auto_headroom: bool) {
        let sections: Vec<Biquad> = curve
            .bands()
            .iter()
            .filter_map(|band| band.biquad(self.sample_rate))
            .collect();
        self.headroom = Self::combined_scale(
            curve,
            self.sample_rate,
            sections.is_empty(),
            preamp_db,
            auto_headroom,
        );
        for chain in self.chains.iter_mut() {
            let kept = chain.len().min(sections.len());
            for (slot, new) in chain[..kept].iter_mut().zip(&sections[..kept]) {
                slot.retune(*new);
            }
            chain.truncate(kept);
            chain.extend_from_slice(&sections[kept..]);
        }
    }

    /// Whether this stage was built for the format now arriving. The filters' coefficients
    /// are derived from the sample rate and there is one chain per channel, so a change in
    /// either means a new stage rather than a reused one.
    pub fn fits(&self, sample_rate: u32, channels: u16) -> bool {
        self.sample_rate == sample_rate && self.channels == channels.max(1)
    }

    /// The headroom and pre-amp this stage applies, combined, in dB. For the engine's
    /// tests and for anything that wants to report the gain staging.
    pub fn headroom_db(&self) -> f64 {
        20.0 * self.headroom.log10()
    }

    /// Filters `samples` in place: interleaved frames, this stage's channel count.
    ///
    /// The headroom is applied on the way in rather than on the way out. Same result —
    /// a constant and a linear filter commute — but it keeps the filter state itself at
    /// the level that will be written out, which is the level a reader of the state would
    /// expect.
    pub fn process(&mut self, samples: &mut [f32]) {
        if self.is_bypass() {
            return;
        }
        let channels = self.channels as usize;
        for frame in samples.chunks_mut(channels) {
            for (sample, chain) in frame.iter_mut().zip(self.chains.iter_mut()) {
                let mut value = *sample as f64 * self.headroom;
                for section in chain.iter_mut() {
                    value = section.process(value);
                }
                *sample = value as f32;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::band::EqBand;
    use super::*;

    const RATE: u32 = 48_000;
    const Q: f32 = 1.41;

    #[test]
    fn a_flat_curve_is_a_bypass_and_touches_nothing() {
        let mut stage = Equalizer::new(&EqCurve::flat(), RATE, 2, 0.0, true);
        assert!(stage.is_bypass());
        assert_eq!(stage.headroom_db(), 0.0);
        let original: Vec<f32> = (0..64).map(|i| (i as f32 / 64.0) - 0.5).collect();
        let mut samples = original.clone();
        stage.process(&mut samples);
        assert_eq!(samples, original, "a bypass may not change a single bit");
    }

    /// Every band of the curve above this rate's Nyquist: there is nothing to filter, so
    /// the stage has to collapse to a bypass rather than apply headroom for a curve that
    /// cannot be heard.
    #[test]
    fn a_curve_that_is_all_above_nyquist_collapses_to_a_bypass() {
        let curve = EqCurve::new([EqBand::new(16_000.0, 12.0, Q)]);
        let mut stage = Equalizer::new(&curve, 16_000, 2, 0.0, true);
        assert!(stage.is_bypass());
        let original = vec![0.9f32, -0.9, 0.5, -0.5];
        let mut samples = original.clone();
        stage.process(&mut samples);
        assert_eq!(samples, original);
    }

    #[test]
    fn a_stage_only_fits_the_format_it_was_built_for() {
        let curve = EqCurve::new([EqBand::new(1_000.0, 6.0, Q)]);
        let stage = Equalizer::new(&curve, RATE, 2, 0.0, true);
        assert!(stage.fits(RATE, 2));
        assert!(!stage.fits(44_100, 2));
        assert!(!stage.fits(RATE, 1));
        // A zero channel count is read as mono, the same way the sink and the gain ramp
        // read it, so it cannot make a stage that fits nothing.
        assert!(Equalizer::new(&curve, RATE, 0, 0.0, true).fits(RATE, 0));
    }

    /// The two channels of a stereo stage must not share filter state: feeding one channel
    /// a signal and the other silence has to leave the silent channel silent.
    #[test]
    fn the_channels_are_filtered_independently() {
        let curve = EqCurve::new([EqBand::new(1_000.0, 12.0, Q)]);
        let mut stage = Equalizer::new(&curve, RATE, 2, 0.0, true);
        let mut samples = Vec::new();
        for index in 0..RATE as usize / 10 {
            let phase = std::f32::consts::TAU * 1_000.0 * index as f32 / RATE as f32;
            samples.push(phase.sin() * 0.5);
            samples.push(0.0);
        }
        stage.process(&mut samples);
        let right_energy: f32 = samples.iter().skip(1).step_by(2).map(|s| s.abs()).sum();
        assert_eq!(
            right_energy, 0.0,
            "the silent channel picked up the other one"
        );
        assert!(samples.iter().step_by(2).any(|s| s.abs() > 0.1));
    }

    #[test]
    fn the_headroom_is_the_curves_peak_plus_the_margin() {
        let curve = EqCurve::new([EqBand::new(1_000.0, 6.0, Q)]);
        let stage = Equalizer::new(&curve, RATE, 2, 0.0, true);
        let expected = -(6.0 + super::super::curve::HEADROOM_MARGIN_DB);
        assert!(
            (stage.headroom_db() - expected).abs() < 0.1,
            "headroom was {} dB, wanted about {expected}",
            stage.headroom_db()
        );
    }

    /// The brief's whole point, at the stage level: with `auto_headroom` off a boosted
    /// band is not turned down to make room for itself — the headroom is exactly 0 dB,
    /// whatever the curve's own peak is.
    #[test]
    fn auto_headroom_off_applies_no_automatic_attenuation() {
        let curve = EqCurve::new([EqBand::new(1_000.0, 6.0, Q)]);
        let stage = Equalizer::new(&curve, RATE, 2, 0.0, false);
        assert_eq!(stage.headroom_db(), 0.0);
    }

    /// With `auto_headroom` off the pre-amp still has to reach the signal: the flag
    /// only switches off the *automatic* attenuation, not the user's own.
    #[test]
    fn auto_headroom_off_still_applies_the_preamp() {
        let curve = EqCurve::new([EqBand::new(1_000.0, 6.0, Q)]);
        let stage = Equalizer::new(&curve, RATE, 2, -3.0, false);
        assert!((stage.headroom_db() - -3.0).abs() < 1e-6);
    }

    /// `retune` has to pick up a change to `auto_headroom` too, the same as a change to
    /// the curve or the pre-amp — this is what lets the settings page's toggle take
    /// effect immediately rather than only on the next format change.
    #[test]
    fn retuning_changes_auto_headroom_too() {
        let curve = EqCurve::new([EqBand::new(1_000.0, 6.0, Q)]);
        let mut stage = Equalizer::new(&curve, RATE, 2, 0.0, false);
        assert_eq!(stage.headroom_db(), 0.0);
        stage.retune(&curve, 0.0, true);
        let expected = -(6.0 + super::super::curve::HEADROOM_MARGIN_DB);
        assert!((stage.headroom_db() - expected).abs() < 0.1);
        stage.retune(&curve, 0.0, false);
        assert_eq!(stage.headroom_db(), 0.0);
    }

    /// A buffer whose length is not a whole number of frames (a decoder can hand one over
    /// at the end of a stream) must not panic or shift the channels.
    #[test]
    fn a_partial_frame_is_handled_rather_than_panicking() {
        let curve = EqCurve::new([EqBand::new(1_000.0, 6.0, Q)]);
        let mut stage = Equalizer::new(&curve, RATE, 2, 0.0, true);
        let mut samples = vec![0.25f32; 5];
        stage.process(&mut samples);
        assert!(samples.iter().all(|sample| sample.is_finite()));
    }

    /// `retune` with the curve it already has must be a no-op on the signal: if it reset
    /// any section's state, this stage would start diverging from one that was simply
    /// left alone — which is the click a live drag would otherwise produce every time it
    /// sent a new curve.
    #[test]
    fn retuning_with_an_unchanged_curve_does_not_disturb_the_filters_state() {
        let curve = EqCurve::new([EqBand::new(1_000.0, 6.0, Q)]);
        let input: Vec<f32> = (0..256).map(|i| (i as f32 * 0.1).sin() * 0.4).collect();

        let mut left_running = Equalizer::new(&curve, RATE, 1, 0.0, true);
        let mut retuned = Equalizer::new(&curve, RATE, 1, 0.0, true);

        let mut first_half_a = input[..128].to_vec();
        left_running.process(&mut first_half_a);
        let mut first_half_b = input[..128].to_vec();
        retuned.process(&mut first_half_b);
        assert_eq!(first_half_a, first_half_b, "both start identically");

        retuned.retune(&curve, 0.0, true);

        let mut second_half_a = input[128..].to_vec();
        left_running.process(&mut second_half_a);
        let mut second_half_b = input[128..].to_vec();
        retuned.process(&mut second_half_b);
        assert_eq!(
            second_half_a, second_half_b,
            "retuning reset the filter's memory"
        );
    }

    /// Changing band count through `retune` (a point added or removed mid-drag) must not
    /// panic and must still leave the stage usable.
    #[test]
    fn retuning_to_a_different_band_count_does_not_panic() {
        let one_band = EqCurve::new([EqBand::new(1_000.0, 6.0, Q)]);
        let two_bands = EqCurve::new([EqBand::new(1_000.0, 6.0, Q), EqBand::new(4_000.0, 4.0, Q)]);
        let mut stage = Equalizer::new(&one_band, RATE, 2, 0.0, true);
        let mut samples = vec![0.3f32; 64];
        stage.process(&mut samples);
        stage.retune(&two_bands, 0.0, true);
        stage.process(&mut samples);
        assert!(samples.iter().all(|sample| sample.is_finite()));
        stage.retune(&EqCurve::flat(), 0.0, true);
        assert!(stage.is_bypass());
    }

    /// The pre-amp alone — no band at all — still has to scale every sample: it is not
    /// read through a filter, just a flat gain before one.
    #[test]
    fn the_preamp_alone_scales_a_bandless_curve() {
        let mut stage = Equalizer::new(&EqCurve::flat(), RATE, 1, -6.0, true);
        assert!(!stage.is_bypass());
        assert!((stage.headroom_db() - -6.0).abs() < 0.01);
        let mut samples = vec![1.0f32; 4];
        stage.process(&mut samples);
        let expected = 10f64.powf(-6.0 / 20.0) as f32;
        for sample in samples {
            assert!((sample - expected).abs() < 1e-4, "{sample} vs {expected}");
        }
    }

    /// A non-finite pre-amp must not reach the signal — the same "never let a NaN touch
    /// the stage" rule the bands themselves follow.
    #[test]
    fn a_non_finite_preamp_is_read_as_no_preamp_at_all() {
        let stage = Equalizer::new(&EqCurve::flat(), RATE, 1, f32::NAN, true);
        assert_eq!(stage.headroom_db(), 0.0);
        assert!(stage.is_bypass());
    }
}
