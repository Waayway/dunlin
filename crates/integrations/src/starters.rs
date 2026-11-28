use std::sync::Arc;

use app_core::{IntegrationKind, Player};
use integration_config::IntegrationsConfig;

use crate::error::IntegrationError;
use crate::lastfm::{Credentials, LastfmClient};
use crate::listenbrainz::ListenBrainzClient;
use crate::mpris::{ArtUrlSource, MprisHandle};
use crate::presence::{DiscordBackend, PresenceHandle, app_id_from_env};
use crate::scrobble::{ListenQueue, ScrobbleHandle, Scrobbler};
use crate::secrets::{SecretStore, keys};
use crate::status::IntegrationStatus;
use crate::window::WindowControl;
use crate::{mpris, presence, scrobble};

/// What every integration needs and none of them owns: the player they follow, the
/// keyring behind the two user secrets, the window MPRIS can raise and the art URLs it
/// reports. Held in one `Arc` so starting an integration again later (a toggle, a new
/// token) does not need the caller to pass them in a second time.
pub(crate) struct Deps {
    pub player: Arc<dyn Player>,
    pub secrets: Arc<dyn SecretStore>,
    pub window: Arc<dyn WindowControl>,
    pub art: Arc<dyn ArtUrlSource>,
}

/// Starts one integration, or says why it is not running. Each returns the handle to keep
/// (`None` when nothing started) next to the status to show.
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
