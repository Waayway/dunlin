use serde::{Deserialize, Serialize};

/// Which ReplayGain tag the engine should normalise a track by.
///
/// `Off` is deliberately a mode rather than "pre-amp 0 dB": with no tag applied at all a
/// track plays exactly as mastered, which is not the same as applying a 0 dB pre-amp on
/// top of a -7 dB album tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReplayGainMode {
    /// Apply no gain tag at all; tracks play as mastered.
    Off,
    /// Per-track gain, so every track in a shuffled queue is equally loud.
    #[default]
    Track,
    /// Per-album gain, so an album keeps the loudness relationship between its tracks.
    Album,
}

impl ReplayGainMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Track => "Per track",
            Self::Album => "Per album",
        }
    }

    /// The order the settings page shows the modes in.
    pub const ALL: [Self; 3] = [Self::Off, Self::Track, Self::Album];
}

/// How far the settings page lets the pre-amp be dragged, in dB. The usual ReplayGain
/// convention is a small positive pre-amp on top of the tag; the negative half is there
/// for someone who wants headroom instead.
pub const PRE_AMP_MIN_DB: f32 = -15.0;
pub const PRE_AMP_MAX_DB: f32 = 15.0;

/// Clamps a pre-amp into the supported range, mapping a non-finite value to 0 dB so a
/// hand-edited config file can never feed a NaN into the gain path.
pub fn clamp_pre_amp_db(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(PRE_AMP_MIN_DB, PRE_AMP_MAX_DB)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_per_track() {
        assert_eq!(ReplayGainMode::default(), ReplayGainMode::Track);
    }

    #[test]
    fn round_trips_through_json_in_snake_case() {
        let text = serde_json::to_string(&ReplayGainMode::Album).unwrap();
        assert_eq!(text, "\"album\"");
        assert_eq!(
            serde_json::from_str::<ReplayGainMode>(&text).unwrap(),
            ReplayGainMode::Album
        );
    }

    #[test]
    fn every_mode_has_a_label_and_is_offered() {
        assert_eq!(ReplayGainMode::ALL.len(), 3);
        for mode in ReplayGainMode::ALL {
            assert!(!mode.label().is_empty());
        }
    }

    #[test]
    fn pre_amp_is_clamped_and_nan_becomes_zero() {
        assert_eq!(clamp_pre_amp_db(3.0), 3.0);
        assert_eq!(clamp_pre_amp_db(99.0), PRE_AMP_MAX_DB);
        assert_eq!(clamp_pre_amp_db(-99.0), PRE_AMP_MIN_DB);
        assert_eq!(clamp_pre_amp_db(f32::NAN), 0.0);
        assert_eq!(clamp_pre_amp_db(f32::INFINITY), 0.0);
    }
}
