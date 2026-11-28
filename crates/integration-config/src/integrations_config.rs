use serde::{Deserialize, Serialize};

use crate::lastfm_config::LastfmConfig;
use crate::listenbrainz_config::ListenBrainzConfig;
use crate::mpris_config::MprisConfig;
use crate::presence_config::PresenceConfig;
use crate::scrobble_config::ScrobbleConfig;

/// Everything the integrations read from the app's settings file (it is one field of
/// `app_settings::Settings`). Each integration has its own table with an `enabled` flag,
/// and every field has a default, so an old or partial file still loads.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct IntegrationsConfig {
    pub mpris: MprisConfig,
    /// Shared by every scrobbling service: queue size and retry policy.
    pub scrobble: ScrobbleConfig,
    pub listenbrainz: ListenBrainzConfig,
    pub lastfm: LastfmConfig,
    pub presence: PresenceConfig,
}

impl IntegrationsConfig {
    /// Forces the hand-editable fields back into a range the integrations can use, so a
    /// typo in the settings file costs at most a default rather than an integration that
    /// cannot start (an empty `bus_name_suffix` is not a valid D-Bus name; an empty URL
    /// is not a URL; a zero-capacity queue would drop every listen it is given).
    ///
    /// Called from `app_settings::Settings::sanitized`, i.e. on every load and every
    /// edit, and it lives here because this is where the fields' ranges are written down.
    pub fn sanitize(&mut self) {
        let defaults = Self::default();
        if self.mpris.bus_name_suffix.trim().is_empty() {
            self.mpris.bus_name_suffix = defaults.mpris.bus_name_suffix;
        }
        if self.mpris.identity.trim().is_empty() {
            self.mpris.identity = defaults.mpris.identity;
        }
        if self.listenbrainz.base_url.trim().is_empty() {
            self.listenbrainz.base_url = defaults.listenbrainz.base_url;
        }
        if self.lastfm.api_url.trim().is_empty() {
            self.lastfm.api_url = defaults.lastfm.api_url;
        }
        self.listenbrainz.timeout_secs = self.listenbrainz.timeout_secs.clamp(1, 120);
        self.lastfm.timeout_secs = self.lastfm.timeout_secs.clamp(1, 120);
        self.scrobble.queue_capacity = self.scrobble.queue_capacity.clamp(1, 100_000);
        self.scrobble.retry_base_secs = self.scrobble.retry_base_secs.max(1);
        self.scrobble.retry_max_secs = self
            .scrobble
            .retry_max_secs
            .max(self.scrobble.retry_base_secs);
        self.scrobble.max_attempts = self.scrobble.max_attempts.max(1);
    }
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
    fn sanitizing_replaces_blank_names_and_urls_with_the_defaults() {
        let mut config = IntegrationsConfig {
            mpris: MprisConfig {
                bus_name_suffix: "  ".to_string(),
                identity: String::new(),
                ..MprisConfig::default()
            },
            listenbrainz: ListenBrainzConfig {
                base_url: String::new(),
                timeout_secs: 0,
                ..ListenBrainzConfig::default()
            },
            lastfm: LastfmConfig {
                api_url: String::new(),
                ..LastfmConfig::default()
            },
            scrobble: ScrobbleConfig {
                queue_capacity: 0,
                retry_base_secs: 0,
                retry_max_secs: 0,
                max_attempts: 0,
                ..ScrobbleConfig::default()
            },
            ..IntegrationsConfig::default()
        };
        config.sanitize();

        let defaults = IntegrationsConfig::default();
        assert_eq!(config.mpris.bus_name_suffix, defaults.mpris.bus_name_suffix);
        assert_eq!(config.mpris.identity, defaults.mpris.identity);
        assert_eq!(config.listenbrainz.base_url, defaults.listenbrainz.base_url);
        assert_eq!(config.listenbrainz.timeout_secs, 1);
        assert_eq!(config.lastfm.api_url, defaults.lastfm.api_url);
        assert_eq!(config.scrobble.queue_capacity, 1);
        assert_eq!(config.scrobble.retry_base_secs, 1);
        assert_eq!(config.scrobble.retry_max_secs, 1);
        assert_eq!(config.scrobble.max_attempts, 1);
    }

    #[test]
    fn sanitizing_leaves_a_deliberate_self_hosted_configuration_alone() {
        let mut config = IntegrationsConfig {
            listenbrainz: ListenBrainzConfig {
                enabled: true,
                base_url: "http://localhost:8100".to_string(),
                timeout_secs: 30,
            },
            ..IntegrationsConfig::default()
        };
        let before = config.clone();
        config.sanitize();
        assert_eq!(config, before);
    }

    #[test]
    fn sanitizing_never_lets_the_retry_ceiling_sit_below_its_floor() {
        let mut config = IntegrationsConfig {
            scrobble: ScrobbleConfig {
                retry_base_secs: 60,
                retry_max_secs: 10,
                ..ScrobbleConfig::default()
            },
            ..IntegrationsConfig::default()
        };
        config.sanitize();
        assert_eq!(config.scrobble.retry_max_secs, 60);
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
