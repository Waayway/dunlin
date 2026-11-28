use app_settings::IntegrationToggles;

use crate::config::IntegrationsConfig;

/// Applies the settings page's four on/off flags to a full `IntegrationsConfig`, leaving
/// every other field (URLs, timeouts, the Discord app id, the MPRIS bus name, the
/// scrobble queue policy) exactly as the config file had it.
///
/// This is the one place the UI's `app_settings::IntegrationToggles` meets this crate's
/// own types, which is why it lives here next to them rather than in `app-ui`: drawing
/// four toggles must not put reqwest, mpris-server and discord-rich-presence into the UI
/// crate's dependency tree.
///
/// Deliberately *only* the flags. A Last.fm session key and a ListenBrainz token are
/// secrets and belong in `secrets::SecretStore`, never in the settings file — so the
/// auth flows ("Connect Last.fm…", "Paste a ListenBrainz token") are the next slice,
/// not something this function can fake.
pub fn apply_toggles(config: &mut IntegrationsConfig, toggles: &IntegrationToggles) {
    config.mpris.enabled = toggles.mpris;
    config.lastfm.enabled = toggles.lastfm;
    config.listenbrainz.enabled = toggles.listenbrainz;
    config.presence.enabled = toggles.discord;
}

/// The flags of a config, for showing it on the settings page.
pub fn toggles_of(config: &IntegrationsConfig) -> IntegrationToggles {
    IntegrationToggles {
        mpris: config.mpris.enabled,
        lastfm: config.lastfm.enabled,
        listenbrainz: config.listenbrainz.enabled,
        discord: config.presence.enabled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_flag_lands_on_its_own_table() {
        let mut config = IntegrationsConfig::default();
        apply_toggles(
            &mut config,
            &IntegrationToggles {
                mpris: false,
                lastfm: true,
                listenbrainz: false,
                discord: true,
            },
        );
        assert!(!config.mpris.enabled);
        assert!(config.lastfm.enabled);
        assert!(!config.listenbrainz.enabled);
        assert!(config.presence.enabled);
    }

    #[test]
    fn nothing_but_the_flags_is_touched() {
        let mut config = IntegrationsConfig::default();
        config.mpris.bus_name_suffix = "dunlin-test".to_string();
        config.listenbrainz.base_url = "http://localhost:8100".to_string();
        config.presence.app_id = "123".to_string();
        config.scrobble.queue_capacity = 7;

        apply_toggles(&mut config, &IntegrationToggles::default());

        assert_eq!(config.mpris.bus_name_suffix, "dunlin-test");
        assert_eq!(config.listenbrainz.base_url, "http://localhost:8100");
        assert_eq!(config.presence.app_id, "123");
        assert_eq!(config.scrobble.queue_capacity, 7);
    }

    #[test]
    fn the_flags_round_trip_through_the_toggles() {
        let toggles = IntegrationToggles {
            mpris: true,
            lastfm: true,
            listenbrainz: false,
            discord: true,
        };
        let mut config = IntegrationsConfig::default();
        apply_toggles(&mut config, &toggles);
        assert_eq!(toggles_of(&config), toggles);
    }

    #[test]
    fn the_defaults_agree_with_this_crates_own_defaults() {
        // If `IntegrationsConfig`'s defaults ever change, the settings file's defaults
        // have to change with them or a fresh install would silently disagree with
        // itself.
        assert_eq!(
            toggles_of(&IntegrationsConfig::default()),
            IntegrationToggles::default()
        );
    }
}
