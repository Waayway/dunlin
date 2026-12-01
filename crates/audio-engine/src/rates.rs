//! Which sample rates an output device can run at, and which one to use when the rate the engine
//! would like is not among them.
//!
//! The engine asks its [`OutputRatePolicy`](crate::engine::OutputRatePolicy) for a rate (the
//! track's own, or a fixed one) and resamples to it. That is only possible if the device runs
//! at that rate. A Mac's default output moves between a speaker, a USB DAC and Bluetooth
//! headphones; one of them may refuse 44.1 kHz (`Sample rate 44100 Hz is not supported`), and
//! playback then failed for every track instead of resampling to a rate the device does offer.

/// Rates tried, nearest first, when the wanted one is unavailable. The usual audio rates: a
/// device that lists a continuous range still gets a rate every DAC and driver agrees on.
const STANDARD_RATES: [u32; 10] = [
    16_000, 22_050, 24_000, 32_000, 44_100, 48_000, 88_200, 96_000, 176_400, 192_000,
];

/// The sample-rate ranges (inclusive, in Hz) a device accepts for one channel count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateSet {
    ranges: Vec<(u32, u32)>,
}

impl RateSet {
    /// `None` when there is nothing usable to choose from (no ranges, or none with
    /// `0 < min <= max`): the caller then keeps the rate it wanted and lets the device say no.
    pub fn new(ranges: impl IntoIterator<Item = (u32, u32)>) -> Option<Self> {
        let ranges: Vec<(u32, u32)> = ranges
            .into_iter()
            .filter(|&(min, max)| min > 0 && min <= max)
            .collect();
        (!ranges.is_empty()).then_some(Self { ranges })
    }

    /// Whether `rate` falls inside one of the ranges.
    pub fn supports(&self, rate: u32) -> bool {
        self.ranges
            .iter()
            .any(|&(min, max)| (min..=max).contains(&rate))
    }

    /// The rate to open the device at: `wanted` when the device runs it, otherwise the standard
    /// rate it does run that is nearest to `wanted` on a ratio scale (a tie goes to the higher
    /// rate), otherwise the device's range boundary nearest to it.
    pub fn pick(&self, wanted: u32) -> u32 {
        if wanted == 0 || self.supports(wanted) {
            return wanted;
        }
        let nearest_standard = STANDARD_RATES
            .iter()
            .copied()
            .filter(|&rate| self.supports(rate))
            .min_by(|&a, &b| {
                distance(a, wanted)
                    .total_cmp(&distance(b, wanted))
                    .then(b.cmp(&a))
            });
        if let Some(rate) = nearest_standard {
            return rate;
        }
        self.ranges
            .iter()
            .flat_map(|&(min, max)| [min, max])
            .min_by(|&a, &b| distance(a, wanted).total_cmp(&distance(b, wanted)))
            .unwrap_or(wanted)
    }
}

/// How far apart two rates are, as a ratio: 44.1 -> 48 and 96 -> 88.2 are both "close", and
/// 44.1 -> 16 is not, which a plain difference in Hz would get backwards for high rates.
fn distance(rate: u32, wanted: u32) -> f64 {
    (f64::from(rate) / f64::from(wanted)).ln().abs()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(ranges: &[(u32, u32)]) -> RateSet {
        RateSet::new(ranges.iter().copied()).expect("a usable set")
    }

    #[test]
    fn a_supported_rate_is_kept() {
        assert_eq!(
            set(&[(44_100, 44_100), (48_000, 48_000)]).pick(44_100),
            44_100
        );
    }

    #[test]
    fn a_continuous_range_keeps_any_rate_inside_it() {
        assert_eq!(set(&[(8_000, 192_000)]).pick(88_200), 88_200);
    }

    #[test]
    fn a_device_without_44k_gets_48k() {
        // The owner's Mac after the default output moved to another device.
        assert_eq!(set(&[(48_000, 48_000)]).pick(44_100), 48_000);
        assert_eq!(
            set(&[(48_000, 48_000), (96_000, 96_000)]).pick(44_100),
            48_000
        );
    }

    #[test]
    fn a_hi_res_track_on_a_48k_device_comes_down_to_48k() {
        assert_eq!(set(&[(44_100, 48_000)]).pick(96_000), 48_000);
        assert_eq!(set(&[(44_100, 48_000)]).pick(192_000), 48_000);
    }

    #[test]
    fn a_narrowband_device_gets_its_nearest_standard_rate() {
        // Bluetooth hands-free profiles.
        assert_eq!(
            set(&[(16_000, 16_000), (24_000, 24_000)]).pick(44_100),
            24_000
        );
    }

    #[test]
    fn nearest_is_measured_as_a_ratio_not_in_hertz() {
        // 44.1 kHz is 1.38x of 32 kHz but 2.18x below 96 kHz: 32 kHz is the nearer one even
        // though the gap in Hz (12.1 vs 51.9) would say so too; the case that matters is a
        // high rate, where Hz would favour the wrong side.
        assert_eq!(
            set(&[(32_000, 32_000), (96_000, 96_000)]).pick(44_100),
            32_000
        );
        // 192 kHz against 44.1 and 96: 96 is 2x below, 44.1 is 4.35x below.
        assert_eq!(
            set(&[(44_100, 44_100), (96_000, 96_000)]).pick(192_000),
            96_000
        );
    }

    #[test]
    fn a_supported_standard_rate_beats_a_nearer_odd_boundary() {
        // 64 kHz is not a standard rate: the standard 16 kHz is chosen even though 64 kHz is
        // exactly as near to 32 kHz on a ratio scale.
        assert_eq!(
            set(&[(16_000, 16_000), (64_000, 64_000)]).pick(32_000),
            16_000
        );
    }

    #[test]
    fn a_range_with_no_standard_rate_falls_back_to_its_boundary() {
        assert_eq!(set(&[(50_000, 60_000)]).pick(44_100), 50_000);
    }

    #[test]
    fn nothing_usable_is_no_set() {
        assert!(RateSet::new([]).is_none());
        assert!(RateSet::new([(0, 48_000), (48_000, 44_100)]).is_none());
    }

    #[test]
    fn zero_is_left_alone() {
        assert_eq!(set(&[(48_000, 48_000)]).pick(0), 0);
    }
}
