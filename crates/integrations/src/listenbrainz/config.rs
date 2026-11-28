use serde::{Deserialize, Serialize};

/// The ListenBrainz part of `IntegrationsConfig`. The token itself is never here: it lives
/// in the `SecretStore` under `keys::LISTENBRAINZ_TOKEN`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ListenBrainzConfig {
    pub enabled: bool,
    /// Override for a self-hosted instance (Maloja, a local ListenBrainz).
    pub base_url: String,
    /// Per-request timeout.
    pub timeout_secs: u64,
}

impl Default for ListenBrainzConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            base_url: "https://api.listenbrainz.org".to_string(),
            timeout_secs: 10,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_off_and_point_at_the_public_instance() {
        let config = ListenBrainzConfig::default();
        assert!(!config.enabled);
        assert_eq!(config.base_url, "https://api.listenbrainz.org");
    }

    #[test]
    fn a_self_hosted_instance_can_be_configured() {
        let config: ListenBrainzConfig =
            serde_json::from_str(r#"{"enabled": true, "base_url": "http://localhost:8100"}"#)
                .unwrap();
        assert!(config.enabled);
        assert_eq!(config.base_url, "http://localhost:8100");
        assert_eq!(config.timeout_secs, 10);
    }
}
