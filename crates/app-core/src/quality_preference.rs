use serde::{Deserialize, Serialize};

/// User preference for stream quality, resolved against what TIDAL actually offers for
/// a track by a `StreamResolver`. Persisted as part of `app_settings::Settings`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, PartialOrd, Ord,
)]
#[serde(rename_all = "snake_case")]
pub enum QualityPreference {
    /// Max available per track, auto fallback to Lossless (the owner's default).
    #[default]
    Max,
    Lossless,
    High,
    Low,
}

impl QualityPreference {
    /// The order the settings page shows the choices in: best first.
    pub const ALL: [Self; 4] = [Self::Max, Self::Lossless, Self::High, Self::Low];

    pub fn label(self) -> &'static str {
        match self {
            Self::Max => "Max (up to hi-res FLAC)",
            Self::Lossless => "Lossless (16-bit FLAC)",
            Self::High => "High (AAC 320k)",
            Self::Low => "Low (AAC 96k)",
        }
    }

    /// Round-trip-stable index, so the preference can live in one `AtomicU8` where the
    /// playback engine and the stream resolver both read it without a lock.
    pub fn as_index(self) -> u8 {
        match self {
            Self::Max => 0,
            Self::Lossless => 1,
            Self::High => 2,
            Self::Low => 3,
        }
    }

    /// The inverse of [`Self::as_index`]; anything out of range is the default, so a
    /// torn or future value can never be an invalid preference.
    pub fn from_index(index: u8) -> Self {
        Self::ALL.get(index as usize).copied().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_max() {
        assert_eq!(QualityPreference::default(), QualityPreference::Max);
    }

    #[test]
    fn every_choice_is_offered_with_a_label() {
        assert_eq!(QualityPreference::ALL.len(), 4);
        for preference in QualityPreference::ALL {
            assert!(!preference.label().is_empty());
        }
    }

    #[test]
    fn the_index_round_trips_and_clamps() {
        for preference in QualityPreference::ALL {
            assert_eq!(
                QualityPreference::from_index(preference.as_index()),
                preference
            );
        }
        assert_eq!(
            QualityPreference::from_index(200),
            QualityPreference::default()
        );
    }

    #[test]
    fn round_trips_through_json_in_snake_case() {
        let text = serde_json::to_string(&QualityPreference::Lossless).unwrap();
        assert_eq!(text, "\"lossless\"");
        assert_eq!(
            serde_json::from_str::<QualityPreference>(&text).unwrap(),
            QualityPreference::Lossless
        );
    }
}
