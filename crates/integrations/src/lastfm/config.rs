use serde::{Deserialize, Serialize};

/// The Last.fm part of `IntegrationsConfig`. The user's session key lives in the
/// `SecretStore` under `keys::LASTFM_SESSION_KEY`; the application's API key and secret
/// come from the environment (see `Credentials`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LastfmConfig {
    pub enabled: bool,
    /// The API root. Overridable so tests (and a proxy) can point elsewhere.
    pub api_url: String,
    pub timeout_secs: u64,
}

impl Default for LastfmConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            api_url: "https://ws.audioscrobbler.com/2.0/".to_string(),
            timeout_secs: 10,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_off_and_point_at_the_public_api() {
        let config = LastfmConfig::default();
        assert!(!config.enabled);
        assert_eq!(config.api_url, "https://ws.audioscrobbler.com/2.0/");
    }

    #[test]
    fn deserializes_a_partial_table() {
        let config: LastfmConfig = serde_json::from_str(r#"{"enabled": true}"#).unwrap();
        assert!(config.enabled);
        assert_eq!(config.timeout_secs, 10);
    }
}
