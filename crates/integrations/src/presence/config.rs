use serde::{Deserialize, Serialize};

/// Which time bar Discord should show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TimestampMode {
    /// "12:34 elapsed", counting up from when the track started.
    #[default]
    Elapsed,
    /// "02:11 left", counting down to the end of the track.
    Remaining,
    /// No time bar at all.
    Off,
}

/// The Discord presence part of `IntegrationsConfig`.
///
/// `enabled: false` is the `--no-presence` switch: nothing connects, nothing is sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PresenceConfig {
    pub enabled: bool,
    /// The Discord application id. Empty means "take it from `DUNLIN_DISCORD_APP_ID`",
    /// and if that is empty too, presence reports `NotConfigured`.
    pub app_id: String,
    pub timestamps: TimestampMode,
    /// The asset key of the image registered with the Discord application, shown as the
    /// large image. Empty sends no image, which is what an application without uploaded
    /// art needs.
    pub large_image: String,
}

impl Default for PresenceConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            app_id: String::new(),
            timestamps: TimestampMode::Elapsed,
            large_image: String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_off_with_no_application_id() {
        let config = PresenceConfig::default();
        assert!(!config.enabled);
        assert!(config.app_id.is_empty());
        assert_eq!(config.timestamps, TimestampMode::Elapsed);
    }

    #[test]
    fn the_timestamp_mode_round_trips_in_snake_case() {
        let config: PresenceConfig =
            serde_json::from_str(r#"{"enabled": true, "timestamps": "remaining"}"#).unwrap();
        assert_eq!(config.timestamps, TimestampMode::Remaining);
        let text = serde_json::to_string(&config).unwrap();
        assert!(text.contains("\"remaining\""), "{text}");
    }

    #[test]
    fn timestamps_can_be_turned_off() {
        let config: PresenceConfig = serde_json::from_str(r#"{"timestamps": "off"}"#).unwrap();
        assert_eq!(config.timestamps, TimestampMode::Off);
    }
}
