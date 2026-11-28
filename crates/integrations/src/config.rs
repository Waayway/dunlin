use serde::{Deserialize, Serialize};

use crate::lastfm::LastfmConfig;
use crate::listenbrainz::ListenBrainzConfig;
use crate::mpris::MprisConfig;
use crate::presence::PresenceConfig;
use crate::scrobble::ScrobbleConfig;

/// Everything the integrations read from the app's config file. Each integration has its
/// own table with an `enabled` flag, and every field has a default, so an old or partial
/// config file still loads.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IntegrationsConfig {
    pub mpris: MprisConfig,
    /// Shared by every scrobbling service: queue size and retry policy.
    pub scrobble: ScrobbleConfig,
    pub listenbrainz: ListenBrainzConfig,
    pub lastfm: LastfmConfig,
    pub presence: PresenceConfig,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_config_is_the_default_config() {
        let config: IntegrationsConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(config, IntegrationsConfig::default());
    }

    #[test]
    fn a_table_can_turn_one_integration_off() {
        let config: IntegrationsConfig =
            serde_json::from_str(r#"{"mpris": {"enabled": false}}"#).unwrap();
        assert!(!config.mpris.enabled);
    }

    #[test]
    fn round_trips_through_json() {
        let config = IntegrationsConfig::default();
        let text = serde_json::to_string(&config).unwrap();
        assert_eq!(
            serde_json::from_str::<IntegrationsConfig>(&text).unwrap(),
            config
        );
    }
}
