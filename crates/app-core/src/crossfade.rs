use std::time::Duration;

use serde::{Deserialize, Serialize};

/// How long two tracks overlap at a track boundary, in whole seconds. `0` — the default —
/// means no overlap at all: the gapless boundary this player has always had.
///
/// Whole seconds rather than a [`Duration`]: it is what the settings page offers (a −/+
/// pair between 0 and [`CrossfadeSecs::MAX_SECS`]) and what the settings file stores, and
/// nobody asks for a 1.37-second crossfade. A persisted user setting, so it lives here in
/// the shared vocabulary rather than in `audio-engine` (which stays free of a dependency
/// on this crate, exactly as [`crate::OutputRatePolicy`] and [`crate::ReplayGainTags`]
/// already arrange for their own types); `playback` converts it to the plain `Duration`
/// the engine's command takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CrossfadeSecs(u8);

impl CrossfadeSecs {
    /// No overlap: every boundary stays gapless.
    pub const OFF: Self = Self(0);

    /// The longest overlap the settings page offers. Longer than this and a short track
    /// would be fading for most of its length.
    pub const MAX_SECS: u8 = 12;

    /// Clamps to `0..=MAX_SECS`, so no out-of-range value can reach the engine.
    pub fn new(secs: u8) -> Self {
        Self(secs.min(Self::MAX_SECS))
    }

    /// The same value with the range re-applied — for a value that arrived as data rather
    /// than through [`CrossfadeSecs::new`] (a hand-edited settings file deserialises
    /// straight into the inner number, which `Settings::sanitized` passes through here).
    pub fn clamped(self) -> Self {
        Self::new(self.0)
    }

    pub fn secs(self) -> u8 {
        self.0
    }

    pub fn is_off(self) -> bool {
        self.0 == 0
    }

    pub fn as_duration(self) -> Duration {
        Duration::from_secs(self.0 as u64)
    }

    /// One step of the settings page's −/+ pair, clamped at both ends.
    pub fn stepped(self, delta: i16) -> Self {
        Self::new((self.0 as i16 + delta).clamp(0, Self::MAX_SECS as i16) as u8)
    }

    /// A short label for the settings page's value readout.
    pub fn label(self) -> String {
        if self.is_off() {
            "Off".to_string()
        } else {
            format!("{} s", self.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_off_and_gapless() {
        let default = CrossfadeSecs::default();
        assert_eq!(default, CrossfadeSecs::OFF);
        assert!(default.is_off());
        assert_eq!(default.as_duration(), Duration::ZERO);
        assert_eq!(default.label(), "Off");
    }

    #[test]
    fn a_value_out_of_range_is_clamped_however_it_arrives() {
        assert_eq!(CrossfadeSecs::new(200).secs(), CrossfadeSecs::MAX_SECS);
        // Deserialising is the one way to build an unclamped value; `clamped` is what
        // `Settings::sanitized` calls on it.
        let hand_edited: CrossfadeSecs = serde_json::from_str("99").unwrap();
        assert_eq!(hand_edited.clamped().secs(), CrossfadeSecs::MAX_SECS);
    }

    #[test]
    fn stepping_stops_at_both_ends() {
        assert_eq!(CrossfadeSecs::OFF.stepped(-1), CrossfadeSecs::OFF);
        assert_eq!(CrossfadeSecs::OFF.stepped(1).secs(), 1);
        let max = CrossfadeSecs::new(CrossfadeSecs::MAX_SECS);
        assert_eq!(max.stepped(1), max);
        assert_eq!(max.stepped(-1).secs(), CrossfadeSecs::MAX_SECS - 1);
    }

    #[test]
    fn seconds_round_trip_as_a_bare_number() {
        let text = serde_json::to_string(&CrossfadeSecs::new(6)).unwrap();
        assert_eq!(text, "6");
        assert_eq!(
            serde_json::from_str::<CrossfadeSecs>(&text).unwrap(),
            CrossfadeSecs::new(6)
        );
    }

    #[test]
    fn the_label_names_the_length() {
        assert_eq!(CrossfadeSecs::new(1).label(), "1 s");
        assert_eq!(CrossfadeSecs::new(12).label(), "12 s");
        assert_eq!(CrossfadeSecs::new(6).as_duration(), Duration::from_secs(6));
    }
}
