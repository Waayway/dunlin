use std::sync::Arc;

use app_core::{ImageSize, Player};

use crate::config::IntegrationsConfig;
use crate::error::IntegrationError;
use crate::lastfm::{Credentials, LastfmClient};
use crate::listenbrainz::ListenBrainzClient;
use crate::mpris::{ArtUrlSource, MprisHandle, TidalCoverArt};
use crate::presence::{DiscordBackend, PresenceHandle, app_id_from_env};
use crate::scrobble::{ListenQueue, ScrobbleHandle, Scrobbler};
use crate::secrets::{SecretStore, keys};
use crate::status::IntegrationStatus;
use crate::window::WindowControl;
use crate::{mpris, presence, scrobble};

/// Everything that is running, and what each part reported at start-up.
///
/// Dropping it stops every thread; `shutdown` does the same and waits.
#[derive(Debug, Default)]
pub struct IntegrationsHandle {
    mpris: Option<MprisHandle>,
    scrobblers: Vec<ScrobbleHandle>,
    presence: Option<PresenceHandle>,
    statuses: Vec<IntegrationStatus>,
}

impl IntegrationsHandle {
    /// One line per integration, in a stable order: MPRIS, ListenBrainz, Last.fm, Discord.
    /// Meant for the settings page.
    pub fn statuses(&self) -> &[IntegrationStatus] {
        &self.statuses
    }

    /// Stops every integration and joins its threads. Idempotent.
    pub fn shutdown(&mut self) {
        if let Some(mpris) = self.mpris.as_mut() {
            mpris.shutdown();
        }
        for scrobbler in &mut self.scrobblers {
            scrobbler.shutdown();
        }
        if let Some(presence) = self.presence.as_mut() {
            presence.shutdown();
        }
    }
}

/// Starts the integrations the config enables.
///
/// Nothing here fails the app: an integration that cannot start (no session bus, no token,
/// no Discord) is reported in `statuses` and skipped. Each running part owns one thread
/// (MPRIS owns two: one for D-Bus, one for commands) and all of them only talk to the
/// player through `app_core::Player`.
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
        let mut handle = IntegrationsHandle::default();

        handle.statuses.push(start_mpris(
            &player,
            &config,
            &window,
            art,
            &mut handle.mpris,
        ));
        handle.statuses.push(start_listenbrainz(
            &player,
            &config,
            secrets.as_ref(),
            &mut handle.scrobblers,
        ));
        handle.statuses.push(start_lastfm(
            &player,
            &config,
            secrets.as_ref(),
            &mut handle.scrobblers,
        ));
        handle
            .statuses
            .push(start_presence(&player, &config, &mut handle.presence));

        for status in &handle.statuses {
            tracing::info!(integration = status.name, state = ?status.state, "integration");
        }
        handle
    }
}

fn start_mpris(
    player: &Arc<dyn Player>,
    config: &IntegrationsConfig,
    window: &Arc<dyn WindowControl>,
    art: Arc<dyn ArtUrlSource>,
    slot: &mut Option<MprisHandle>,
) -> IntegrationStatus {
    if !config.mpris.enabled {
        return IntegrationStatus::disabled("MPRIS");
    }
    match mpris::start(
        Arc::clone(player),
        Arc::clone(window),
        art,
        config.mpris.clone(),
    ) {
        Ok(handle) => {
            *slot = Some(handle);
            IntegrationStatus::running("MPRIS")
        }
        Err(err) => IntegrationStatus::from_error("MPRIS", &IntegrationError::from(err)),
    }
}

fn start_listenbrainz(
    player: &Arc<dyn Player>,
    config: &IntegrationsConfig,
    secrets: &dyn SecretStore,
    handles: &mut Vec<ScrobbleHandle>,
) -> IntegrationStatus {
    let name = "ListenBrainz";
    if !config.listenbrainz.enabled {
        return IntegrationStatus::disabled(name);
    }
    let token = secret(secrets, keys::LISTENBRAINZ_TOKEN);
    let client = match ListenBrainzClient::new(&config.listenbrainz, &token) {
        Ok(client) => Arc::new(client),
        Err(err) => return IntegrationStatus::from_error(name, &IntegrationError::from(err)),
    };
    start_scrobbler(name, player, config, client, "listenbrainz", handles)
}

fn start_lastfm(
    player: &Arc<dyn Player>,
    config: &IntegrationsConfig,
    secrets: &dyn SecretStore,
    handles: &mut Vec<ScrobbleHandle>,
) -> IntegrationStatus {
    let name = "Last.fm";
    if !config.lastfm.enabled {
        return IntegrationStatus::disabled(name);
    }
    let credentials = match Credentials::from_env() {
        Ok(credentials) => credentials,
        Err(err) => return IntegrationStatus::from_error(name, &IntegrationError::from(err)),
    };
    let session_key = secret(secrets, keys::LASTFM_SESSION_KEY);
    let client = match LastfmClient::new(&config.lastfm, credentials, &session_key) {
        Ok(client) => Arc::new(client),
        Err(err) => return IntegrationStatus::from_error(name, &IntegrationError::from(err)),
    };
    start_scrobbler(name, player, config, client, "lastfm", handles)
}

fn start_scrobbler(
    name: &'static str,
    player: &Arc<dyn Player>,
    config: &IntegrationsConfig,
    client: Arc<dyn Scrobbler>,
    queue_name: &str,
    handles: &mut Vec<ScrobbleHandle>,
) -> IntegrationStatus {
    let queue = match open_queue(config, queue_name) {
        Ok(queue) => queue,
        Err(err) => return IntegrationStatus::from_error(name, &err),
    };
    match scrobble::start(Arc::clone(player), client, queue, config.scrobble.clone()) {
        Ok(handle) => {
            handles.push(handle);
            IntegrationStatus::running(name)
        }
        Err(err) => IntegrationStatus::from_error(name, &IntegrationError::Thread(err.to_string())),
    }
}

fn open_queue(
    config: &IntegrationsConfig,
    queue_name: &str,
) -> Result<ListenQueue, IntegrationError> {
    let capacity = config.scrobble.queue_capacity;
    let queue = match &config.scrobble.queue_dir {
        Some(dir) => ListenQueue::at(dir.join(format!("scrobbles-{queue_name}.jsonl")), capacity),
        None => ListenQueue::in_app_data_dir(queue_name, capacity),
    };
    queue.map_err(|err| IntegrationError::Queue(err.to_string()))
}

fn start_presence(
    player: &Arc<dyn Player>,
    config: &IntegrationsConfig,
    slot: &mut Option<PresenceHandle>,
) -> IntegrationStatus {
    let name = "Discord";
    if !config.presence.enabled {
        return IntegrationStatus::disabled(name);
    }
    let app_id = match app_id_from_env(&config.presence) {
        Ok(app_id) => app_id,
        Err(err) => return IntegrationStatus::from_error(name, &IntegrationError::from(err)),
    };
    match presence::start(
        Arc::clone(player),
        Box::new(DiscordBackend::new(&app_id)),
        config.presence.clone(),
    ) {
        Ok(handle) => {
            *slot = Some(handle);
            IntegrationStatus::running(name)
        }
        Err(err) => IntegrationStatus::from_error(name, &IntegrationError::Thread(err.to_string())),
    }
}

/// A secret that is missing or unreadable is an empty string: the integration then reports
/// `NotConfigured`, which is what the user needs to see either way.
fn secret(secrets: &dyn SecretStore, key: &str) -> String {
    match secrets.get(key) {
        Ok(Some(value)) => value,
        Ok(None) => String::new(),
        Err(err) => {
            tracing::warn!(key, %err, "could not read a secret");
            String::new()
        }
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
    use crate::secrets::MemorySecretStore;
    use crate::status::IntegrationState;
    use crate::window::IgnoreWindowControl;
    use app_core::TrackDuration;
    use app_fakes::FakePlayer;
    use std::time::{Duration, Instant};

    fn player() -> Arc<FakePlayer> {
        Arc::new(FakePlayer::new())
    }

    fn state(statuses: &[IntegrationStatus], name: &str) -> IntegrationState {
        statuses
            .iter()
            .find(|status| status.name == name)
            .map(|status| status.state.clone())
            .unwrap_or_else(|| panic!("no status for {name}"))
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
            state(handle.statuses(), "ListenBrainz"),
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
        match state(handle.statuses(), "Discord") {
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
        match state(handle.statuses(), "Last.fm") {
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
            state(handle.statuses(), "ListenBrainz"),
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
        match state(handle.statuses(), "MPRIS") {
            IntegrationState::Running | IntegrationState::NotConfigured(_) => {}
            other => panic!("unexpected state: {other:?}"),
        }
        handle.shutdown();
    }
}
