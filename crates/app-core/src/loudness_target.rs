use serde::{Deserialize, Serialize};

/// The loudness every levelled track is pulled towards, in whole LUFS.
///
/// Whole numbers rather than an `f32`: it is what the settings page offers (a −/+ pair)
/// and what the file stores, and nobody can hear the difference between -14 and
/// -14.3 LUFS. A persisted user setting, so it lives here in the shared vocabulary
/// rather than in `audio-engine` — exactly as [`crate::CrossfadeSecs`] and
/// [`crate::ReplayGainTags`] already arrange; `playback` converts it to the plain `f32`
/// the engine's command takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LoudnessTarget(i8);

impl LoudnessTarget {
    /// -14 LUFS: where the streaming services settled, and the owner's answer for this
    /// item. A fresh install uses this (though leveling itself starts off).
    pub const DEFAULT: Self = Self(-14);

    /// The range the settings page offers. -23 LUFS is the broadcast standard (EBU R128)
    /// at the quiet end; -9 LUFS is about as loud as a modern master gets, and asking
    /// for more would mean every track hits the peak limit instead of the target.
    pub const MIN_LUFS: i8 = -23;
    pub const MAX_LUFS: i8 = -9;

    /// Clamps into `MIN_LUFS..=MAX_LUFS`, so no out-of-range target can reach the engine.
    pub fn new(lufs: i8) -> Self {
        Self(lufs.clamp(Self::MIN_LUFS, Self::MAX_LUFS))
    }

    /// The same value with the range re-applied — for a value that arrived as data
    /// rather than through [`LoudnessTarget::new`] (a hand-edited settings file
    /// deserialises straight into the inner number, which `Settings::sanitized` passes
    /// through here).
    pub fn clamped(self) -> Self {
        Self::new(self.0)
    }

    pub fn lufs(self) -> f32 {
        self.0 as f32
    }

    /// One step of the settings page's −/+ pair, clamped at both ends.
    pub fn stepped(self, delta: i16) -> Self {
        Self::new((self.0 as i16 + delta).clamp(Self::MIN_LUFS as i16, Self::MAX_LUFS as i16) as i8)
    }

    /// A short label for the settings page's value readout.
    pub fn label(self) -> String {
        format!("{} LUFS", self.0)
    }
}

impl Default for LoudnessTarget {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_minus_fourteen() {
        assert_eq!(LoudnessTarget::default(), LoudnessTarget::DEFAULT);
        assert_eq!(LoudnessTarget::default().lufs(), -14.0);
        assert_eq!(LoudnessTarget::default().label(), "-14 LUFS");
    }

    #[test]
    fn a_value_out_of_range_is_clamped_however_it_arrives() {
        assert_eq!(
            LoudnessTarget::new(0).lufs(),
            LoudnessTarget::MAX_LUFS as f32
        );
        assert_eq!(
            LoudnessTarget::new(-60).lufs(),
            LoudnessTarget::MIN_LUFS as f32
        );
        let hand_edited: LoudnessTarget = serde_json::from_str("-99").unwrap();
        assert_eq!(
            hand_edited.clamped().lufs(),
            LoudnessTarget::MIN_LUFS as f32
        );
    }

    #[test]
    fn stepping_stops_at_both_ends() {
        let quietest = LoudnessTarget::new(LoudnessTarget::MIN_LUFS);
        assert_eq!(quietest.stepped(-1), quietest);
        assert_eq!(
            quietest.stepped(1).lufs(),
            LoudnessTarget::MIN_LUFS as f32 + 1.0
        );
        let loudest = LoudnessTarget::new(LoudnessTarget::MAX_LUFS);
        assert_eq!(loudest.stepped(1), loudest);
        assert_eq!(
            loudest.stepped(-1).lufs(),
            LoudnessTarget::MAX_LUFS as f32 - 1.0
        );
    }

    #[test]
    fn the_target_round_trips_as_a_bare_number() {
        let text = serde_json::to_string(&LoudnessTarget::new(-18)).unwrap();
        assert_eq!(text, "-18");
        assert_eq!(
            serde_json::from_str::<LoudnessTarget>(&text).unwrap(),
            LoudnessTarget::new(-18)
        );
    }
}
