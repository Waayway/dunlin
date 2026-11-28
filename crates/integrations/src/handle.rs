use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use app_core::IntegrationKind;
use integration_config::IntegrationsConfig;

use crate::mpris::MprisHandle;
use crate::presence::PresenceHandle;
use crate::scrobble::{ScrobbleHandle, ScrobbleStats};
use crate::starters::{self, Deps};
use crate::status::IntegrationStatus;
use crate::status_hub::StatusHub;

/// Everything that is running, what each part reports, and the one place a change is
/// applied to it.
///
/// `apply` is what makes a toggle on the settings page live: it compares the new config
/// with the one in hand and starts or stops **only** the integrations whose own table
/// changed, so turning Discord on does not disconnect MPRIS or lose a queued scrobble.
/// Dropping the handle stops every thread; `shutdown` does the same and waits.
pub struct IntegrationsHandle {
    /// `None` only for the `Default` handle, which the `--fake` run uses to mean "no
    /// integrations at all": there is nothing to start, so `apply` has nothing to do.
    deps: Option<Arc<Deps>>,
    config: IntegrationsConfig,
    mpris: Option<MprisHandle>,
    listenbrainz: Option<ScrobbleHandle>,
    lastfm: Option<ScrobbleHandle>,
    presence: Option<PresenceHandle>,
    /// One per kind, at `IntegrationKind::index()`.
    statuses: Vec<IntegrationStatus>,
    hub: Arc<StatusHub>,
}

impl Default for IntegrationsHandle {
    fn default() -> Self {
        Self {
            deps: None,
            config: IntegrationsConfig::default(),
            mpris: None,
            listenbrainz: None,
            lastfm: None,
            presence: None,
            statuses: IntegrationKind::ALL
                .iter()
                .map(|kind| IntegrationStatus::disabled(*kind))
                .collect(),
            hub: Arc::new(StatusHub::new()),
        }
    }
}

/// Hand-written so that no secret-bearing client, player or window can ever reach a log
/// line through it: only the statuses, which are built for display.
impl fmt::Debug for IntegrationsHandle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("IntegrationsHandle")
            .field("statuses", &self.statuses)
            .finish_non_exhaustive()
    }
}

impl IntegrationsHandle {
    pub(crate) fn new(deps: Deps, config: IntegrationsConfig) -> Self {
        Self {
            deps: Some(Arc::new(deps)),
            config,
            ..Self::default()
        }
    }

    /// One line per integration, in a stable order: MPRIS, ListenBrainz, Last.fm, Discord.
    /// Meant for the settings page.
    pub fn statuses(&self) -> &[IntegrationStatus] {
        &self.statuses
    }

    /// The config currently in effect.
    pub fn config(&self) -> &IntegrationsConfig {
        &self.config
    }

    /// Every later status change, as a stream. The settings page wants this: Discord may
    /// connect minutes after start-up, and a scrobbler can start needing attention.
    pub fn subscribe(&self) -> Receiver<Vec<IntegrationStatus>> {
        self.hub.subscribe()
    }

    /// Whether Discord presence currently has Discord on the other end (`None` when
    /// presence is not running at all).
    pub fn discord_connected(&self) -> Option<bool> {
        self.presence.as_ref().map(|handle| handle.is_connected())
    }

    /// The live queue length and last-submitted time of a scrobbling service, if it is
    /// running.
    pub fn scrobble_stats(&self, kind: IntegrationKind) -> Option<Arc<ScrobbleStats>> {
        let handle = match kind {
            IntegrationKind::ListenBrainz => self.listenbrainz.as_ref(),
            IntegrationKind::Lastfm => self.lastfm.as_ref(),
            _ => None,
        };
        handle.map(|handle| Arc::clone(handle.stats()))
    }

    /// Starts everything the config enables. Called once, by `Integrations::start`.
    pub(crate) fn start_all(&mut self) {
        for kind in IntegrationKind::ALL {
            self.restart(kind);
        }
        for status in &self.statuses {
            tracing::info!(integration = status.name(), state = ?status.state, "integration");
        }
        self.hub.broadcast(&self.statuses);
    }

    /// Applies a new config, starting and stopping only what actually changed.
    ///
    /// The scrobble table (queue size, retry policy) is shared, so changing it restarts
    /// both scrobblers — they hold their queue files open with that policy baked in.
    pub fn apply(&mut self, config: IntegrationsConfig) {
        if config == self.config {
            return;
        }
        let old = std::mem::replace(&mut self.config, config);
        let new = self.config.clone();
        let scrobble_changed = new.scrobble != old.scrobble;
        let before = self.statuses.clone();

        if new.mpris != old.mpris {
            self.restart(IntegrationKind::Mpris);
        }
        if new.listenbrainz != old.listenbrainz || scrobble_changed {
            self.restart(IntegrationKind::ListenBrainz);
        }
        if new.lastfm != old.lastfm || scrobble_changed {
            self.restart(IntegrationKind::Lastfm);
        }
        if new.presence != old.presence {
            self.restart(IntegrationKind::Discord);
        }

        if self.statuses != before {
            self.hub.broadcast(&self.statuses);
        }
    }

    /// Restarts one integration even though its config did not change — what a *secret*
    /// changing needs, since a token lives in the keyring and not in the config (a saved
    /// ListenBrainz token, a completed or revoked Last.fm session).
    pub fn reload(&mut self, kind: IntegrationKind) {
        self.restart(kind);
        self.hub.broadcast(&self.statuses);
    }

    /// Stops every integration and joins its threads. Idempotent.
    pub fn shutdown(&mut self) {
        if let Some(mpris) = self.mpris.as_mut() {
            mpris.shutdown();
        }
        if let Some(listenbrainz) = self.listenbrainz.as_mut() {
            listenbrainz.shutdown();
        }
        if let Some(lastfm) = self.lastfm.as_mut() {
            lastfm.shutdown();
        }
        if let Some(presence) = self.presence.as_mut() {
            presence.shutdown();
        }
    }

    /// Stops `kind` if it is running and starts it again from the current config.
    fn restart(&mut self, kind: IntegrationKind) {
        let Some(deps) = self.deps.clone() else {
            return;
        };
        self.stop(kind);
        let status = match kind {
            IntegrationKind::Mpris => {
                let (handle, status) = starters::start_mpris(&deps, &self.config);
                self.mpris = handle;
                status
            }
            IntegrationKind::ListenBrainz => {
                let (handle, status) = starters::start_listenbrainz(&deps, &self.config);
                self.listenbrainz = handle;
                status
            }
            IntegrationKind::Lastfm => {
                let (handle, status) = starters::start_lastfm(&deps, &self.config);
                self.lastfm = handle;
                status
            }
            IntegrationKind::Discord => {
                let (handle, status) = starters::start_presence(&deps, &self.config);
                self.presence = handle;
                status
            }
        };
        self.statuses[kind.index()] = status;
    }

    /// Stops one integration and waits for its thread, so a restart cannot race the
    /// previous instance for the bus name or the queue file.
    fn stop(&mut self, kind: IntegrationKind) {
        match kind {
            IntegrationKind::Mpris => {
                if let Some(mut handle) = self.mpris.take() {
                    handle.shutdown();
                }
            }
            IntegrationKind::ListenBrainz => {
                if let Some(mut handle) = self.listenbrainz.take() {
                    handle.shutdown();
                }
            }
            IntegrationKind::Lastfm => {
                if let Some(mut handle) = self.lastfm.take() {
                    handle.shutdown();
                }
            }
            IntegrationKind::Discord => {
                if let Some(mut handle) = self.presence.take() {
                    handle.shutdown();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mpris::NoArtUrls;
    use crate::runner::Integrations;
    use crate::secrets::SecretStore as _;
    use crate::secrets::{MemorySecretStore, keys};
    use crate::status::IntegrationState;
    use crate::window::IgnoreWindowControl;
    use app_core::Player;
    use app_fakes::FakePlayer;
    use integration_config::{ListenBrainzConfig, MprisConfig, ScrobbleConfig};

    /// MPRIS off, so these tests never touch the session bus; the queues go to a tempdir.
    fn config(dir: &tempfile::TempDir) -> IntegrationsConfig {
        IntegrationsConfig {
            mpris: MprisConfig {
                enabled: false,
                ..MprisConfig::default()
            },
            scrobble: ScrobbleConfig {
                queue_dir: Some(dir.path().to_path_buf()),
                ..ScrobbleConfig::default()
            },
            ..IntegrationsConfig::default()
        }
    }

    fn with_listenbrainz(config: &IntegrationsConfig, enabled: bool) -> IntegrationsConfig {
        IntegrationsConfig {
            listenbrainz: ListenBrainzConfig {
                enabled,
                ..config.listenbrainz.clone()
            },
            ..config.clone()
        }
    }

    fn start(config: IntegrationsConfig, secrets: Arc<MemorySecretStore>) -> IntegrationsHandle {
        Integrations::start_with_art(
            Arc::new(FakePlayer::new()) as Arc<dyn Player>,
            config,
            secrets,
            Arc::new(IgnoreWindowControl),
            Arc::new(NoArtUrls),
        )
    }

    fn state(handle: &IntegrationsHandle, kind: IntegrationKind) -> IntegrationState {
        handle.statuses()[kind.index()].state.clone()
    }

    #[test]
    fn turning_one_integration_on_starts_only_that_one() {
        let dir = tempfile::tempdir().unwrap();
        let secrets = Arc::new(MemorySecretStore::with(keys::LISTENBRAINZ_TOKEN, "a-token"));
        let mut handle = start(config(&dir), Arc::clone(&secrets));
        assert_eq!(
            state(&handle, IntegrationKind::ListenBrainz),
            IntegrationState::Disabled
        );

        handle.apply(with_listenbrainz(&config(&dir), true));

        assert_eq!(
            state(&handle, IntegrationKind::ListenBrainz),
            IntegrationState::Running
        );
        // Nothing else was touched: all three were and stay disabled.
        for kind in [
            IntegrationKind::Mpris,
            IntegrationKind::Lastfm,
            IntegrationKind::Discord,
        ] {
            assert_eq!(state(&handle, kind), IntegrationState::Disabled, "{kind:?}");
        }
        handle.shutdown();
    }

    #[test]
    fn turning_it_off_again_stops_it_without_a_restart_of_the_app() {
        let dir = tempfile::tempdir().unwrap();
        let secrets = Arc::new(MemorySecretStore::with(keys::LISTENBRAINZ_TOKEN, "a-token"));
        let mut handle = start(with_listenbrainz(&config(&dir), true), secrets);
        assert!(
            handle
                .scrobble_stats(IntegrationKind::ListenBrainz)
                .is_some()
        );

        handle.apply(config(&dir));

        assert_eq!(
            state(&handle, IntegrationKind::ListenBrainz),
            IntegrationState::Disabled
        );
        assert!(
            handle
                .scrobble_stats(IntegrationKind::ListenBrainz)
                .is_none()
        );
    }

    #[test]
    fn a_status_change_reaches_a_subscriber_and_an_unchanged_config_does_not() {
        let dir = tempfile::tempdir().unwrap();
        let secrets = Arc::new(MemorySecretStore::with(keys::LISTENBRAINZ_TOKEN, "a-token"));
        let mut handle = start(config(&dir), Arc::clone(&secrets));
        let updates = handle.subscribe();

        handle.apply(config(&dir));
        assert!(
            updates.try_recv().is_err(),
            "an identical config must not restart anything"
        );

        handle.apply(with_listenbrainz(&config(&dir), true));
        let statuses = updates.try_recv().expect("the change is broadcast");
        assert_eq!(
            statuses[IntegrationKind::ListenBrainz.index()].state,
            IntegrationState::Running
        );
        handle.shutdown();
    }

    #[test]
    fn a_token_saved_after_start_up_only_needs_a_reload() {
        let dir = tempfile::tempdir().unwrap();
        let secrets = Arc::new(MemorySecretStore::new());
        let mut handle = start(with_listenbrainz(&config(&dir), true), Arc::clone(&secrets));
        // No token yet: it says so rather than failing.
        assert!(matches!(
            state(&handle, IntegrationKind::ListenBrainz),
            IntegrationState::NotConfigured(_)
        ));

        secrets.set(keys::LISTENBRAINZ_TOKEN, "a-token").unwrap();
        handle.reload(IntegrationKind::ListenBrainz);

        assert_eq!(
            state(&handle, IntegrationKind::ListenBrainz),
            IntegrationState::Running
        );
        handle.shutdown();
    }

    #[test]
    fn the_default_handle_has_nothing_to_start_and_nothing_to_stop() {
        let mut handle = IntegrationsHandle::default();
        assert_eq!(handle.statuses().len(), IntegrationKind::ALL.len());
        handle.apply(IntegrationsConfig::default());
        for status in handle.statuses() {
            assert_eq!(status.state, IntegrationState::Disabled);
        }
        handle.shutdown();
    }

    #[test]
    fn debug_shows_the_statuses_and_nothing_else() {
        let text = format!("{:?}", IntegrationsHandle::default());
        assert!(text.contains("statuses"), "{text}");
        assert!(!text.contains("secrets"), "{text}");
    }
}
