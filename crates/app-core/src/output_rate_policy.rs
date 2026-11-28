use serde::{Deserialize, Serialize};

/// What sample rate the output sink runs at — a persisted user setting, so it lives
/// here in the shared vocabulary rather than in `audio-engine` (which stays free of a
/// dependency on this crate, exactly as [`crate::ReplayGainTags`] already arranges for
/// its own gain type). `playback` maps this onto the engine's own policy enum.
///
/// Hi-res makes this a real choice: a 24/96 track after a 16/44.1 one either reopens
/// the device at 96 kHz (bit-exact, but a device reopen mid-queue) or is resampled into
/// a rate the device already runs at (one open for the whole session, but every track
/// pays resampling).
///
/// The measured trade-off is in the phase 2c report; `Native` is the default because
/// the cost it avoids (resampling everything, always) is unconditional while the cost
/// it pays (one reopen) only happens at an actual rate change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputRatePolicy {
    /// Reopen the sink at each track's own rate. No resampling ever.
    #[default]
    Native,
    /// Keep the sink at this rate and resample every track into it. The sink is never
    /// reopened for a rate change, so a rate boundary is as seamless as a same-rate one.
    Fixed(u32),
}

impl OutputRatePolicy {
    /// The sink rate to use for a track decoded at `native`.
    pub fn output_rate_for(self, native: u32) -> u32 {
        match self {
            Self::Native => native,
            Self::Fixed(rate) if rate > 0 => rate,
            // A `Fixed(0)` would be a caller bug; falling back to native keeps it
            // inaudible rather than dividing by zero downstream.
            Self::Fixed(_) => native,
        }
    }

    /// The rates the settings page offers, in the order it shows them.
    pub const FIXED_CHOICES: [u32; 4] = [44_100, 48_000, 96_000, 192_000];

    /// A short label for the settings page and the report.
    pub fn label(self) -> String {
        match self {
            Self::Native => "Follow the track (bit-exact)".to_string(),
            Self::Fixed(rate) => format!("Fixed {:.1} kHz", rate as f32 / 1000.0),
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

    #[test]
    fn round_trips_through_json() {
        for policy in [OutputRatePolicy::Native, OutputRatePolicy::Fixed(96_000)] {
            let text = serde_json::to_string(&policy).unwrap();
            assert_eq!(
                serde_json::from_str::<OutputRatePolicy>(&text).unwrap(),
                policy
            );
        }
    }

    #[test]
    fn every_offered_rate_has_a_label() {
        for rate in OutputRatePolicy::FIXED_CHOICES {
            assert!(OutputRatePolicy::Fixed(rate).label().contains("kHz"));
        }
        assert!(OutputRatePolicy::Native.label().contains("track"));
    }
}
