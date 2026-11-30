use std::collections::VecDeque;

use super::k_weighting::KWeighting;
use super::measurement::LoudnessMeasurement;

/// The gating block length of EBU R128: 400 ms, overlapping by 75 %, i.e. one new
/// (400 ms) block every 100 ms.
const BLOCK_STEPS: usize = 4;
const STEPS_PER_SECOND: u32 = 10;

/// Blocks quieter than this are not music and never count (R128's absolute gate).
const ABSOLUTE_GATE_LUFS: f64 = -70.0;
/// The relative gate sits 10 LU below the ungated mean of everything above the absolute
/// gate, which is what stops long quiet passages from dragging an album's level down.
const RELATIVE_GATE_LU: f64 = -10.0;
/// BS.1770's calibration offset: it cancels the K-weighting's +0.691 dB at 1 kHz, so a
/// full-scale 1 kHz sine in one channel reads exactly -3.01 LUFS.
const OFFSET_DB: f64 = -0.691;

/// An EBU R128 integrated-loudness meter, fed the samples of one track as they play.
///
/// Accumulates ~8 bytes per 100 ms of audio (one `f64` per gating block), so measuring a
/// ten-minute track costs about 48 kB and two biquads per sample per channel — cheap
/// enough to run on the playback thread, which is where the samples already are.
///
/// Only whole blocks count: the last partial 400 ms of a track is dropped, as the
/// standard intends.
pub struct LoudnessMeter {
    sample_rate: u32,
    channels: usize,
    /// One filter per channel: K-weighting is stateful, so channels cannot share one.
    filters: Vec<KWeighting>,
    /// R128 channel weights, `1.0` except for a surround pair (`+1.5 dB`) and an LFE
    /// channel (not counted at all).
    weights: Vec<f64>,
    /// Weighted sum of squares for the 100 ms step being filled.
    step_sum: f64,
    frames_in_step: usize,
    frames_per_step: usize,
    /// The last [`BLOCK_STEPS`] completed steps, so each new step closes one overlapping
    /// 400 ms block without keeping the samples themselves.
    recent_steps: VecDeque<f64>,
    /// Mean square per gating block, in the order they were measured.
    block_powers: Vec<f64>,
    peak: f32,
}

impl LoudnessMeter {
    pub fn new(sample_rate: u32, channels: u16) -> Self {
        let channels = channels.max(1) as usize;
        let sample_rate = sample_rate.max(1);
        Self {
            sample_rate,
            channels,
            filters: (0..channels)
                .map(|_| KWeighting::new(sample_rate))
                .collect(),
            weights: (0..channels).map(|index| weight(index, channels)).collect(),
            step_sum: 0.0,
            frames_in_step: 0,
            frames_per_step: (sample_rate / STEPS_PER_SECOND).max(1) as usize,
            recent_steps: VecDeque::with_capacity(BLOCK_STEPS),
            block_powers: Vec::new(),
            peak: 0.0,
        }
    }

    /// Whether this meter was built for `sample_rate` and `channels`. A track whose
    /// format changes mid-stream (or a meter reused across a boundary) needs a new one:
    /// the filter coefficients and the step length both depend on the rate.
    pub fn fits(&self, sample_rate: u32, channels: u16) -> bool {
        self.sample_rate == sample_rate.max(1) && self.channels == channels.max(1) as usize
    }

    /// Feeds interleaved samples, as decoded — before any volume ramp, ReplayGain or
    /// leveling gain, since the point is to measure the track as mastered.
    pub fn push(&mut self, interleaved: &[f32]) {
        for frame in interleaved.chunks(self.channels) {
            for (index, sample) in frame.iter().enumerate() {
                let magnitude = sample.abs();
                if magnitude > self.peak {
                    self.peak = magnitude;
                }
                let weighted = self.filters[index].process(*sample);
                self.step_sum += self.weights[index] * weighted * weighted;
            }
            // A final short frame (a buffer whose length is not a whole number of
            // frames) still counts as a frame: dropping it would drift the step length.
            self.frames_in_step += 1;
            if self.frames_in_step >= self.frames_per_step {
                self.close_step();
            }
        }
    }

    /// The integrated loudness and peak of everything pushed so far, or `None` when
    /// there is nothing to report: under 400 ms of audio, or nothing above the absolute
    /// gate (silence, or a fade-in on its own).
    pub fn measurement(&self) -> Option<LoudnessMeasurement> {
        let absolute_gate = power_of(ABSOLUTE_GATE_LUFS);
        let above_absolute: Vec<f64> = self
            .block_powers
            .iter()
            .copied()
            .filter(|power| *power > absolute_gate)
            .collect();
        if above_absolute.is_empty() {
            return None;
        }
        let relative_gate = power_of(loudness_of(mean(&above_absolute)) + RELATIVE_GATE_LU);
        let gated: Vec<f64> = above_absolute
            .into_iter()
            .filter(|power| *power > relative_gate)
            .collect();
        // The relative gate is derived from these very blocks, so it can only empty the
        // set in pathological float cases; falling back to `None` keeps the caller from
        // ever storing a loudness computed from no blocks at all.
        if gated.is_empty() {
            return None;
        }
        Some(LoudnessMeasurement {
            integrated_lufs: loudness_of(mean(&gated)) as f32,
            peak: self.peak,
        })
    }

    fn close_step(&mut self) {
        if self.recent_steps.len() == BLOCK_STEPS {
            self.recent_steps.pop_front();
        }
        self.recent_steps.push_back(self.step_sum);
        if self.recent_steps.len() == BLOCK_STEPS {
            let frames = (self.frames_per_step * BLOCK_STEPS) as f64;
            self.block_powers
                .push(self.recent_steps.iter().sum::<f64>() / frames);
        }
        self.step_sum = 0.0;
        self.frames_in_step = 0;
    }
}

/// BS.1770's channel weights for the usual layouts: left/right/centre count once, a
/// surround pair counts +1.5 dB, and an LFE channel is not counted at all. Anything with
/// a layout this cannot name (4, 7, 8 channels) weights every channel once, which is the
/// safe reading — it can only be a fraction of a dB off, never a wrong decision.
fn weight(index: usize, channels: usize) -> f64 {
    const SURROUND: f64 = 1.41;
    match (channels, index) {
        (6, 3) => 0.0, // 5.1: L R C LFE Ls Rs
        (6, 4) | (6, 5) => SURROUND,
        (5, 3) | (5, 4) => SURROUND, // 5.0: L R C Ls Rs
        _ => 1.0,
    }
}

fn mean(powers: &[f64]) -> f64 {
    powers.iter().sum::<f64>() / powers.len() as f64
}

/// Mean square -> LUFS.
fn loudness_of(power: f64) -> f64 {
    if power <= 0.0 {
        return f64::NEG_INFINITY;
    }
    OFFSET_DB + 10.0 * power.log10()
}

/// LUFS -> mean square, the inverse of [`loudness_of`], for comparing a gate threshold
/// against block powers without taking a logarithm per block.
fn power_of(loudness: f64) -> f64 {
    10f64.powf((loudness - OFFSET_DB) / 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loudness_and_power_are_inverses() {
        for lufs in [-70.0, -23.0, -14.0, -3.01] {
            assert!((loudness_of(power_of(lufs)) - lufs).abs() < 1e-9, "{lufs}");
        }
        assert_eq!(loudness_of(0.0), f64::NEG_INFINITY);
    }

    #[test]
    fn a_meter_knows_which_format_it_was_built_for() {
        let meter = LoudnessMeter::new(44_100, 2);
        assert!(meter.fits(44_100, 2));
        assert!(!meter.fits(48_000, 2));
        assert!(!meter.fits(44_100, 1));
        // Degenerate formats are normalised the same way the constructor does.
        assert!(LoudnessMeter::new(0, 0).fits(1, 1));
    }

    #[test]
    fn the_lfe_channel_is_not_counted_and_surrounds_count_extra() {
        assert_eq!(weight(3, 6), 0.0);
        assert_eq!(weight(4, 6), 1.41);
        assert_eq!(weight(0, 2), 1.0);
        assert_eq!(weight(1, 2), 1.0);
        // An unnameable layout weights everything once rather than guessing.
        assert_eq!(weight(7, 8), 1.0);
    }
}
