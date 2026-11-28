use serde::{Deserialize, Serialize};

/// The MPRIS part of `IntegrationsConfig`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MprisConfig {
    /// Off means: do not even connect to the session bus.
    pub enabled: bool,
    /// Appended to `org.mpris.MediaPlayer2.`; must be a valid D-Bus name element. Two
    /// instances of the app cannot own the same name, so tests vary it.
    pub bus_name_suffix: String,
    /// The friendly name desktop widgets show.
    pub identity: String,
    /// The `.desktop` file basename, without the extension.
    pub desktop_entry: String,
}

impl Default for MprisConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            bus_name_suffix: "dunlin".to_string(),
            identity: "Dunlin".to_string(),
            desktop_entry: "dunlin".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_enabled_with_the_app_bus_name() {
        let config = MprisConfig::default();
        assert!(config.enabled);
        assert_eq!(config.bus_name_suffix, "dunlin");
    }

    #[test]
    fn deserializes_a_partial_table() {
        let config: MprisConfig = serde_json::from_str(r#"{"enabled": false}"#).unwrap();
        assert!(!config.enabled);
        assert_eq!(config.identity, "Dunlin");
    }
}
