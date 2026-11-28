//! Starting the desktop integrations, and keeping them in step with the settings.

use std::sync::{Arc, Mutex, MutexGuard};

use app_core::{ImageLoader, ImageSize, Player};
use app_settings::SettingsHub;
use integrations::mpris::ArtUrlSource;
use integrations::{Integrations, IntegrationsHandle, SecretStore, WindowControl};

use crate::art_urls::CachedArtUrls;

/// The running integrations plus the thread that applies settings changes to them.
///
/// The handle is behind a `Mutex` because two sides reach for it: this crate's settings
/// watcher (which starts and stops integrations when a toggle changes) and the UI (which
/// reads the statuses and saves a token). A `Mutex` and not a channel because every
/// operation is a short, blocking start/stop that the caller wants the result of.
pub struct IntegrationsRuntime {
    handle: Arc<Mutex<IntegrationsHandle>>,
}

impl IntegrationsRuntime {
    /// Starts whatever the saved settings enable and follows them from then on.
    ///
    /// `art` is the app's cover cache, so a widget gets a `file://` URL for a cover this
    /// machine already has (see `CachedArtUrls`).
    pub fn start(
        player: Arc<dyn Player>,
        settings: &Arc<SettingsHub>,
        secrets: Arc<dyn SecretStore>,
        window: Arc<dyn WindowControl>,
        images: Arc<dyn ImageLoader>,
    ) -> Self {
        let art: Arc<dyn ArtUrlSource> = Arc::new(CachedArtUrls::new(images, ImageSize::W640));
        let handle = Arc::new(Mutex::new(Integrations::start_with_art(
            player,
            settings.current().integrations,
            secrets,
            window,
            art,
        )));
        spawn_settings_watcher(settings, Arc::clone(&handle));
        Self { handle }
    }

    /// The shared handle, for the status and token seam the settings page talks to.
    pub fn handle(&self) -> Arc<Mutex<IntegrationsHandle>> {
        Arc::clone(&self.handle)
    }

    /// An already-stopped runtime: `--fake` without `--fake-integrations`, where nothing
    /// may touch the session bus, the keyring or the network.
    pub fn off() -> Self {
        Self {
            handle: Arc::new(Mutex::new(IntegrationsHandle::default())),
        }
    }

    /// Stops every integration and waits for its threads. Called from gpui's quit hook.
    pub fn shutdown(&self) {
        lock(&self.handle).shutdown();
    }
}

/// Applies a settings change to the integrations on a thread of its own.
///
/// It is a thread and not a gpui task because `apply` starts and stops threads (a D-Bus
/// connection, a scrobble worker) and can block for as long as a shutdown takes to join —
/// which must never happen on the thread that is drawing. `IntegrationsHandle::apply`
/// itself only touches the integrations whose own config changed, so an unrelated setting
/// (the theme, the cache size) costs one comparison here and nothing else.
fn spawn_settings_watcher(settings: &Arc<SettingsHub>, handle: Arc<Mutex<IntegrationsHandle>>) {
    let updates = settings.subscribe();
    let spawned = std::thread::Builder::new()
        .name("dunlin-integrations-settings".to_string())
        .spawn(move || {
            while let Ok(settings) = updates.recv() {
                lock(&handle).apply(settings.integrations);
            }
            tracing::debug!("the integrations settings watcher stopped");
        });
    if let Err(err) = spawned {
        tracing::warn!(%err, "no settings watcher: integration toggles need a restart");
    }
}

/// A poisoned lock here means a previous caller panicked while starting an integration.
/// The integrations are all independently restartable, so carrying on with the handle is
/// better than taking the app down with it.
pub(crate) fn lock(handle: &Arc<Mutex<IntegrationsHandle>>) -> MutexGuard<'_, IntegrationsHandle> {
    match handle.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::IntegrationKind;
    use integrations::IntegrationState;

    #[test]
    fn a_runtime_that_is_off_reports_everything_disabled_and_shuts_down_cleanly() {
        let runtime = IntegrationsRuntime::off();
        let handle = Arc::clone(&runtime.handle);
        assert_eq!(lock(&handle).statuses().len(), IntegrationKind::ALL.len());
        for status in lock(&handle).statuses() {
            assert_eq!(status.state, IntegrationState::Disabled);
        }
        runtime.shutdown();
        runtime.shutdown();
    }

    /// The settings watcher is what makes a toggle live; this is the plumbing of it,
    /// without a window: a saved settings change has to reach `apply`.
    #[test]
    fn a_settings_change_reaches_the_integrations() {
        let hub = Arc::new(SettingsHub::load(
            Box::new(app_settings::MemoryStore::new()),
        ));
        let handle = Arc::new(Mutex::new(IntegrationsHandle::default()));
        spawn_settings_watcher(&hub, Arc::clone(&handle));

        hub.update(|settings| settings.integrations.listenbrainz.enabled = true);

        // The watcher is another thread; wait for it to have applied the change.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !lock(&handle).config().listenbrainz.enabled {
            assert!(
                std::time::Instant::now() < deadline,
                "the change never arrived"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}
