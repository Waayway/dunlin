use std::sync::Arc;

use app_core::{IntegrationKind, Player};
use integration_config::IntegrationsConfig;

use crate::art::ArtUrlSource;
use crate::error::IntegrationError;
use crate::lastfm::{Credentials, LastfmClient};
use crate::listenbrainz::ListenBrainzClient;
#[cfg(mpris)]
use crate::mpris::{self, MprisHandle};
use crate::presence::PresenceHandle;
#[cfg(not(target_os = "android"))]
use crate::presence::{self, DiscordBackend, app_id_from_env};
use crate::scrobble;
use crate::scrobble::{ListenQueue, ScrobbleHandle, Scrobbler};
use crate::secrets::{SecretStore, keys};
use crate::status::IntegrationStatus;
use crate::window::WindowControl;

/// What every integration needs and none of them owns: the player they follow, the
/// keyring behind the two user secrets, the window MPRIS can raise and the art URLs it
/// reports. Held in one `Arc` so starting an integration again later (a toggle, a new
/// token) does not need the caller to pass them in a second time.
pub(crate) struct Deps {
    pub player: Arc<dyn Player>,
    pub secrets: Arc<dyn SecretStore>,
    /// Only MPRIS raises the window and only MPRIS reports an art URL, so wherever MPRIS
    /// is absent (Android, macOS, Windows) these two are carried and never read. Kept
    /// rather than `cfg`-ed away so the app builds `Deps` the same way on every platform
    /// and whatever media session comes next — `MediaSessionService` on the phone,
    /// `MPRemoteCommandCenter`/SMTC on the desktops — has them waiting.
    #[cfg_attr(not(mpris), allow(dead_code))]
    pub window: Arc<dyn WindowControl>,
    #[cfg_attr(not(mpris), allow(dead_code))]
    pub art: Arc<dyn ArtUrlSource>,
}

/// Starts one integration, or says why it is not running. Each returns the handle to keep
/// (`None` when nothing started) next to the status to show.
#[cfg(mpris)]
pub(crate) fn start_mpris(
    deps: &Deps,
    config: &IntegrationsConfig,
) -> (Option<MprisHandle>, IntegrationStatus) {
    let kind = IntegrationKind::Mpris;
    if !config.mpris.enabled {
        return (None, IntegrationStatus::disabled(kind));
    }
    match mpris::start(
        Arc::clone(&deps.player),
        Arc::clone(&deps.window),
        Arc::clone(&deps.art),
        config.mpris.clone(),
    ) {
        Ok(handle) => (Some(handle), IntegrationStatus::running(kind)),
        Err(err) => (
            None,
            IntegrationStatus::from_error(kind, &IntegrationError::from(err)),
        ),
    }
}

pub(crate) fn start_listenbrainz(
    deps: &Deps,
    config: &IntegrationsConfig,
) -> (Option<ScrobbleHandle>, IntegrationStatus) {
    let kind = IntegrationKind::ListenBrainz;
    if !config.listenbrainz.enabled {
        return (None, IntegrationStatus::disabled(kind));
    }
    let token = secret(deps.secrets.as_ref(), keys::LISTENBRAINZ_TOKEN);
    let client = match ListenBrainzClient::new(&config.listenbrainz, &token) {
        Ok(client) => Arc::new(client),
        Err(err) => {
            return (
                None,
                IntegrationStatus::from_error(kind, &IntegrationError::from(err)),
            );
        }
    };
    start_scrobbler(kind, deps, config, client, "listenbrainz")
}

pub(crate) fn start_lastfm(
    deps: &Deps,
    config: &IntegrationsConfig,
) -> (Option<ScrobbleHandle>, IntegrationStatus) {
    let kind = IntegrationKind::Lastfm;
    if !config.lastfm.enabled {
        return (None, IntegrationStatus::disabled(kind));
    }
    let credentials = match Credentials::from_env() {
        Ok(credentials) => credentials,
        Err(err) => {
            return (
                None,
                IntegrationStatus::from_error(kind, &IntegrationError::from(err)),
            );
        }
    };
    let session_key = secret(deps.secrets.as_ref(), keys::LASTFM_SESSION_KEY);
    let client = match LastfmClient::new(&config.lastfm, credentials, &session_key) {
        Ok(client) => Arc::new(client),
        Err(err) => {
            return (
                None,
                IntegrationStatus::from_error(kind, &IntegrationError::from(err)),
            );
        }
    };
    start_scrobbler(kind, deps, config, client, "lastfm")
}

#[cfg(not(target_os = "android"))]
pub(crate) fn start_presence(
    deps: &Deps,
    config: &IntegrationsConfig,
) -> (Option<PresenceHandle>, IntegrationStatus) {
    let kind = IntegrationKind::Discord;
    if !config.presence.enabled {
        return (None, IntegrationStatus::disabled(kind));
    }
    let app_id = match app_id_from_env(&config.presence) {
        Ok(app_id) => app_id,
        Err(err) => {
            return (
                None,
                IntegrationStatus::from_error(kind, &IntegrationError::from(err)),
            );
        }
    };
    match presence::start(
        Arc::clone(&deps.player),
        Box::new(DiscordBackend::new(&app_id)),
        config.presence.clone(),
    ) {
        Ok(handle) => (Some(handle), IntegrationStatus::running(kind)),
        Err(err) => (
            None,
            IntegrationStatus::from_error(kind, &IntegrationError::Thread(err.to_string())),
        ),
    }
}

/// Android has no D-Bus and no desktop Discord client: both report themselves disabled,
/// which is what the settings page already knows how to show. The phone's media session
/// is `MediaSessionService` on the Kotlin side (phase 9b), not this seam.
#[cfg(target_os = "android")]
pub(crate) fn start_mpris(
    _deps: &Deps,
    _config: &IntegrationsConfig,
) -> (Option<crate::mpris::MprisHandle>, IntegrationStatus) {
    (None, IntegrationStatus::disabled(IntegrationKind::Mpris))
}

/// macOS and Windows: no D-Bus either, but unlike Android they have *no replacement wired
/// up at all* yet (`MPRemoteCommandCenter` / `SystemMediaTransportControls` — see
/// `docs/macos-build.md`). Reporting `Unsupported` rather than `Disabled` is the
/// difference between the settings row saying "this does not exist here" and inviting the
/// user to switch on a toggle that cannot do anything.
#[cfg(all(not(mpris), not(target_os = "android")))]
pub(crate) fn start_mpris(
    _deps: &Deps,
    _config: &IntegrationsConfig,
) -> (Option<crate::mpris::MprisHandle>, IntegrationStatus) {
    (
        None,
        IntegrationStatus::from_error(
            IntegrationKind::Mpris,
            &IntegrationError::from(crate::mpris::MprisError::Unsupported),
        ),
    )
}

#[cfg(target_os = "android")]
pub(crate) fn start_presence(
    _deps: &Deps,
    _config: &IntegrationsConfig,
) -> (Option<PresenceHandle>, IntegrationStatus) {
    (None, IntegrationStatus::disabled(IntegrationKind::Discord))
}

fn start_scrobbler(
    kind: IntegrationKind,
    deps: &Deps,
    config: &IntegrationsConfig,
    client: Arc<dyn Scrobbler>,
    queue_name: &str,
) -> (Option<ScrobbleHandle>, IntegrationStatus) {
    let queue = match open_queue(config, queue_name) {
        Ok(queue) => queue,
        Err(err) => return (None, IntegrationStatus::from_error(kind, &err)),
    };
    match scrobble::start(
        Arc::clone(&deps.player),
        client,
        queue,
        config.scrobble.clone(),
    ) {
        Ok(handle) => (Some(handle), IntegrationStatus::running(kind)),
        Err(err) => (
            None,
            IntegrationStatus::from_error(kind, &IntegrationError::Thread(err.to_string())),
        ),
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
