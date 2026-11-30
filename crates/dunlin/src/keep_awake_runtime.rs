//! Starting the keep-awake watcher, and keeping its on/off flag in step with the
//! settings.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use app_core::Player;
use app_settings::SettingsHub;
use integrations::awake::{self, AwakeHandle};

/// The running keep-awake watcher plus the shared flag its thread reads.
///
/// The flag is an `AtomicBool` rather than a settings subscription inside
/// `integrations`: that crate's concern is the desktop services, not the app's settings
/// document, and the watcher only ever needs one bit of it. This crate owns both objects,
/// so this is where they are joined — the same place `IntegrationsRuntime` joins the
/// settings hub to the integration handles.
pub struct KeepAwakeRuntime {
    enabled: Arc<AtomicBool>,
    handle: Option<AwakeHandle>,
}

impl KeepAwakeRuntime {
    pub fn start(player: Arc<dyn Player>, settings: &Arc<SettingsHub>) -> Self {
        let enabled = Arc::new(AtomicBool::new(settings.current().keep_awake));
        let inhibitor = awake::default_inhibitor();
        tracing::debug!(inhibitor = inhibitor.name(), "keep-awake inhibitor chosen");
        let handle = match awake::start(player, inhibitor, Arc::clone(&enabled)) {
            Ok(handle) => Some(handle),
            Err(err) => {
                tracing::warn!(%err, "no keep-awake watcher: the screen may blank while playing");
                None
            }
        };
        spawn_settings_watcher(settings, Arc::clone(&enabled));
        Self { enabled, handle }
    }

    /// Nothing running: `--fake` without `--fake-integrations`, where no system service
    /// may be touched. The flag still exists, so the settings page behaves the same.
    pub fn off() -> Self {
        Self {
            enabled: Arc::new(AtomicBool::new(false)),
            handle: None,
        }
    }

    /// Stops the watcher, which releases a held inhibitor. Called from gpui's quit hook.
    pub fn shutdown(&mut self) {
        self.enabled.store(false, Ordering::Relaxed);
        if let Some(handle) = self.handle.as_mut() {
            handle.shutdown();
        }
    }
}

/// A thread (not a gpui task) for the same reason the integrations' watcher is one: it
/// outlives any one frame and must never block the thread that is drawing. All it does is
/// copy one bool, so a change is live within the watcher's next poll.
fn spawn_settings_watcher(settings: &Arc<SettingsHub>, enabled: Arc<AtomicBool>) {
    let updates = settings.subscribe();
    let spawned = std::thread::Builder::new()
        .name("dunlin-keep-awake-settings".to_string())
        .spawn(move || {
            while let Ok(settings) = updates.recv() {
                enabled.store(settings.keep_awake, Ordering::Relaxed);
            }
            tracing::debug!("the keep-awake settings watcher stopped");
        });
    if let Err(err) = spawned {
        tracing::warn!(%err, "no keep-awake settings watcher: the toggle needs a restart");
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use app_fakes::FakePlayer;

    use super::*;

    fn hub(keep_awake: bool) -> Arc<SettingsHub> {
        let hub = Arc::new(SettingsHub::load(
            Box::new(app_settings::MemoryStore::new()),
        ));
        hub.update(|settings| settings.keep_awake = keep_awake);
        hub
    }

    #[test]
    fn a_runtime_that_is_off_holds_nothing_and_shuts_down_cleanly() {
        let mut runtime = KeepAwakeRuntime::off();
        assert!(!runtime.enabled.load(Ordering::Relaxed));
        runtime.shutdown();
        runtime.shutdown();
    }

    /// The watcher itself cannot be observed without a system bus; what this proves is
    /// the plumbing — a saved `keep_awake` change reaches the flag the thread reads.
    #[test]
    fn a_settings_change_reaches_the_flag() {
        let hub = hub(true);
        let player: Arc<dyn Player> = Arc::new(FakePlayer::new());
        let mut runtime = KeepAwakeRuntime::start(player, &hub);
        assert!(runtime.enabled.load(Ordering::Relaxed));

        hub.update(|settings| settings.keep_awake = false);
        let deadline = Instant::now() + Duration::from_secs(5);
        while runtime.enabled.load(Ordering::Relaxed) && Instant::now() < deadline {
            std::thread::yield_now();
        }
        assert!(
            !runtime.enabled.load(Ordering::Relaxed),
            "turning the setting off must reach the watcher's flag"
        );
        runtime.shutdown();
    }
}
