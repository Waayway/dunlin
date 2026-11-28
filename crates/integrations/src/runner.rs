use std::sync::Arc;

use app_core::{ImageSize, Player};
use integration_config::IntegrationsConfig;

use crate::handle::IntegrationsHandle;
use crate::mpris::{ArtUrlSource, TidalCoverArt};
use crate::secrets::SecretStore;
use crate::starters::Deps;
use crate::window::WindowControl;

/// Starts the integrations the config enables.
///
/// Nothing here fails the app: an integration that cannot start (no session bus, no token,
/// no Discord) is reported in `statuses` and skipped. Each running part owns one thread
/// (MPRIS owns two: one for D-Bus, one for commands) and all of them only talk to the
/// player through `app_core::Player`.
///
/// The returned handle is also how a change is applied later — `apply` for a new config,
/// `reload` after a secret changed — so the app never has to stop everything to turn one
/// integration on.
pub struct Integrations;

impl Integrations {
    pub fn start(
        player: Arc<dyn Player>,
        config: IntegrationsConfig,
        secrets: Arc<dyn SecretStore>,
        window: Arc<dyn WindowControl>,
    ) -> IntegrationsHandle {
        Self::start_with_art(
            player,
            config,
            secrets,
            window,
            Arc::new(TidalCoverArt::new(ImageSize::W640)),
        )
    }

    /// The same, with the caller's own source of `mpris:artUrl` (a `file://` URL from the
    /// app's cover cache, say).
    pub fn start_with_art(
        player: Arc<dyn Player>,
        config: IntegrationsConfig,
        secrets: Arc<dyn SecretStore>,
        window: Arc<dyn WindowControl>,
        art: Arc<dyn ArtUrlSource>,
    ) -> IntegrationsHandle {
        let deps = Deps {
            player,
            secrets,
            window,
            art,
        };
        let mut handle = IntegrationsHandle::new(deps, config);
        handle.start_all();
        handle
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http_testing::{Canned, FakeServer};
    use crate::listenbrainz::ListenBrainzConfig;
    use crate::mpris::MprisConfig;
    use crate::presence::PresenceConfig;
    use crate::scrobble::ScrobbleConfig;
    use crate::secrets::{MemorySecretStore, keys};
    use crate::status::{IntegrationState, IntegrationStatus};
    use crate::window::IgnoreWindowControl;
    use app_core::{IntegrationKind, TrackDuration};
    use app_fakes::FakePlayer;
    use std::time::{Duration, Instant};

    fn player() -> Arc<FakePlayer> {
        Arc::new(FakePlayer::new())
    }

    fn state(statuses: &[IntegrationStatus], kind: IntegrationKind) -> IntegrationState {
        statuses
            .iter()
            .find(|status| status.kind == kind)
            .map(|status| status.state.clone())
            .unwrap_or_else(|| panic!("no status for {kind:?}"))
    }

    /// Everything off: the config's job is to be able to turn each part off.
    fn all_off() -> IntegrationsConfig {
        IntegrationsConfig {
            mpris: MprisConfig {
                enabled: false,
                ..MprisConfig::default()
            },
            ..IntegrationsConfig::default()
        }
    }

    #[test]
    fn with_everything_off_nothing_starts_and_shutdown_is_immediate() {
        let mut handle = Integrations::start(
            player(),
            all_off(),
            Arc::new(MemorySecretStore::new()),
            Arc::new(IgnoreWindowControl),
        );
        assert_eq!(handle.statuses().len(), 4);
        for status in handle.statuses() {
            assert_eq!(status.state, IntegrationState::Disabled, "{status:?}");
        }
        handle.shutdown();
        handle.shutdown();
    }

    #[test]
    fn a_scrobbler_without_a_token_reports_not_configured_and_does_not_run() {
        let config = IntegrationsConfig {
            listenbrainz: ListenBrainzConfig {
                enabled: true,
                ..ListenBrainzConfig::default()
            },
            ..all_off()
        };
        let handle = Integrations::start(
            player(),
            config,
            Arc::new(MemorySecretStore::new()),
            Arc::new(IgnoreWindowControl),
        );
        assert!(matches!(
            state(handle.statuses(), IntegrationKind::ListenBrainz),
            IntegrationState::NotConfigured(_)
        ));
    }

    #[test]
    fn discord_without_an_application_id_reports_not_configured() {
        let config = IntegrationsConfig {
            presence: PresenceConfig {
                enabled: true,
                ..PresenceConfig::default()
            },
            ..all_off()
        };
        let handle = Integrations::start(
            player(),
            config,
            Arc::new(MemorySecretStore::new()),
            Arc::new(IgnoreWindowControl),
        );
        // A developer machine with DUNLIN_DISCORD_APP_ID set would start it instead; both
        // are correct, a panic is not.
        match state(handle.statuses(), IntegrationKind::Discord) {
            IntegrationState::NotConfigured(_) | IntegrationState::Running => {}
            other => panic!("unexpected state: {other:?}"),
        }
    }

    #[test]
    fn last_fm_without_an_api_key_reports_not_configured() {
        let config = IntegrationsConfig {
            lastfm: crate::lastfm::LastfmConfig {
                enabled: true,
                ..crate::lastfm::LastfmConfig::default()
            },
            ..all_off()
        };
        let handle = Integrations::start(
            player(),
            config,
            Arc::new(MemorySecretStore::with(keys::LASTFM_SESSION_KEY, "key")),
            Arc::new(IgnoreWindowControl),
        );
        match state(handle.statuses(), IntegrationKind::Lastfm) {
            IntegrationState::NotConfigured(_) | IntegrationState::Running => {}
            other => panic!("unexpected state: {other:?}"),
        }
    }

    #[test]
    fn a_configured_scrobbler_follows_the_player_all_the_way_to_the_service() {
        let server = FakeServer::start(vec![
            // now-playing, then the scrobble once half the track has played.
            Canned::ok(r#"{"status": "ok"}"#),
            Canned::ok(r#"{"status": "ok"}"#),
        ]);
        let dir = tempfile::tempdir().unwrap();
        let config = IntegrationsConfig {
            listenbrainz: ListenBrainzConfig {
                enabled: true,
                base_url: server.base_url().to_string(),
                timeout_secs: 5,
            },
            scrobble: ScrobbleConfig {
                queue_dir: Some(dir.path().to_path_buf()),
                ..ScrobbleConfig::default()
            },
            ..all_off()
        };
        let player = player();
        let mut handle = Integrations::start(
            Arc::clone(&player) as Arc<dyn Player>,
            config,
            Arc::new(MemorySecretStore::with(keys::LISTENBRAINZ_TOKEN, "a-token")),
            Arc::new(IgnoreWindowControl),
        );
        assert_eq!(
            state(handle.statuses(), IntegrationKind::ListenBrainz),
            IntegrationState::Running
        );

        // A short track, played past half its length one second at a time.
        let mut tracks = app_fakes::build_tracks();
        tracks.truncate(1);
        tracks[0].duration = TrackDuration::from_secs(60);
        pollster::block_on(player.load_queue(
            tracks,
            0,
            app_core::PlayContext::None,
            String::new(),
        ))
        .unwrap();
        pollster::block_on(player.play()).unwrap();
        for second in 0..=31 {
            pollster::block_on(player.seek(TrackDuration::from_secs(second))).unwrap();
        }

        let deadline = Instant::now() + Duration::from_secs(10);
        while server.requests().len() < 2 {
            assert!(
                Instant::now() < deadline,
                "the service only saw {:?}",
                server.requests()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        let requests = server.requests();
        let kinds: Vec<String> = requests
            .iter()
            .filter_map(|request| serde_json::from_str::<serde_json::Value>(&request.body).ok())
            .map(|body| body["listen_type"].as_str().unwrap_or_default().to_string())
            .collect();
        assert_eq!(kinds, vec!["playing_now", "single"]);

        handle.shutdown();
    }

    #[test]
    fn mpris_starts_when_a_session_bus_is_there_and_shuts_down_cleanly() {
        let config = IntegrationsConfig {
            mpris: MprisConfig {
                enabled: true,
                bus_name_suffix: format!("dunlin.assembly{}", std::process::id()),
                ..MprisConfig::default()
            },
            ..all_off()
        };
        let mut handle = Integrations::start(
            player(),
            config,
            Arc::new(MemorySecretStore::new()),
            Arc::new(IgnoreWindowControl),
        );
        // No session bus on a headless host: then it must say so rather than fail.
        match state(handle.statuses(), IntegrationKind::Mpris) {
            IntegrationState::Running | IntegrationState::NotConfigured(_) => {}
            other => panic!("unexpected state: {other:?}"),
        }
        handle.shutdown();
    }
}
