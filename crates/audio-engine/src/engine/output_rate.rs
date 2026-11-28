/// What sample rate the output sink runs at.
///
/// Hi-res makes this a real choice: a 24/96 track after a 16/44.1 one either
/// reopens the device at 96 kHz (bit-exact, but a device reopen mid-queue) or
/// is resampled into a rate the device already runs at (one open for the whole
/// session, but every track pays resampling).
///
/// The measured trade-off is in the phase 2c report; `Native` is the default
/// because the cost it avoids (resampling everything, always) is unconditional
/// while the cost it pays (one reopen) only happens at an actual rate change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputRatePolicy {
    /// Reopen the sink at each track's own rate. No resampling ever.
    #[default]
    Native,
    /// Keep the sink at this rate and resample every track into it. The sink
    /// is never reopened for a rate change, so a rate boundary is as seamless
    /// as a same-rate one.
    Fixed(u32),
}

impl OutputRatePolicy {
    /// The sink rate to use for a track decoded at `native`.
    pub fn output_rate_for(self, native: u32) -> u32 {
        match self {
            Self::Native => native,
            Self::Fixed(rate) if rate > 0 => rate,
            // A `Fixed(0)` would be a caller bug; falling back to native keeps
            // it inaudible rather than dividing by zero downstream.
            Self::Fixed(_) => native,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_follows_the_track() {
        assert_eq!(OutputRatePolicy::Native.output_rate_for(96_000), 96_000);
        assert_eq!(OutputRatePolicy::default(), OutputRatePolicy::Native);
    }

    #[test]
    fn fixed_pins_the_device_rate() {
        assert_eq!(
            OutputRatePolicy::Fixed(48_000).output_rate_for(96_000),
            48_000
        );
    }

    #[test]
    fn a_zero_fixed_rate_falls_back_to_native() {
        assert_eq!(OutputRatePolicy::Fixed(0).output_rate_for(44_100), 44_100);
    }
}
