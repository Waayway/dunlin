use std::time::Duration;

/// How long a volume change, pause/resume or seek takes to fade, so the
/// sample stream never jumps discontinuously (which is audible as a click).
const RAMP_SECONDS: f32 = 0.010;

/// What to do once a fade-to-silence (started for `Pause` or `Seek`)
/// finishes settling at zero gain.
pub(super) enum FadeGoal {
    None,
    Pause,
    Seek(Duration),
}

/// A gain value that chases a target by at most one ~10ms ramp's worth of
/// change per frame, regardless of how many frames a single call covers.
pub(super) struct GainRamp {
    applied: f32,
    target: f32,
}

impl GainRamp {
    pub fn new() -> Self {
        Self {
            applied: 0.0,
            target: 0.0,
        }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn is_settled(&self) -> bool {
        (self.applied - self.target).abs() <= f32::EPSILON
    }

    /// Applies the ramp in place, frame by frame, multiplying by
    /// `extra_scale` (e.g. ReplayGain) on top of the ramped value.
    pub fn apply(
        &mut self,
        samples: &mut [f32],
        channels: u16,
        sample_rate: u32,
        extra_scale: f32,
    ) {
        let channels = channels.max(1) as usize;
        let step = 1.0 / (sample_rate.max(1) as f32 * RAMP_SECONDS);
        for frame in samples.chunks_mut(channels) {
            if self.applied < self.target {
                self.applied = (self.applied + step).min(self.target);
            } else if self.applied > self.target {
                self.applied = (self.applied - step).max(self.target);
            }
            let gain = self.applied * extra_scale;
            for sample in frame.iter_mut() {
                *sample *= gain;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ramps_up_to_target_within_the_ramp_window() {
        let mut ramp = GainRamp::new();
        ramp.set_target(1.0);
        // 10ms at 1000Hz = 10 frames to settle.
        let mut samples = vec![1.0f32; 10];
        ramp.apply(&mut samples, 1, 1_000, 1.0);
        assert!(ramp.is_settled());
        assert!((samples[9] - 1.0).abs() < 1e-4);
        assert!(
            samples[0] < samples[9],
            "gain should increase monotonically"
        );
    }

    #[test]
    fn extra_scale_multiplies_the_ramped_gain() {
        let mut ramp = GainRamp::new();
        ramp.set_target(1.0);
        let mut samples = vec![1.0f32; 100];
        ramp.apply(&mut samples, 1, 1_000, 0.5);
        assert!((samples[99] - 0.5).abs() < 1e-4);
    }
}
