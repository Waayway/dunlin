use std::sync::Mutex;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, MutexGuard};

use app_core::{CatalogFilter, ListenWatch, PlayerState, Services, Track};
use app_queue::SleepTimer as SleepTimerState;
use app_settings::Settings;

use crate::config::CoreConfig;
use crate::dto::{PlayerSnapshot, SleepTimer};
use crate::error::FacadeError;
use crate::track_cache::TrackCache;

/// The headless application facade: the whole app, minus a UI.
///
/// Holds the services behind `app_core`'s traits, the persisted settings and the two
/// pieces of state that belong to neither (the sleep timer and the listen watch), and
/// exposes the app's operations as async methods over [`crate::dto`] records. See the
/// crate docs for the three rules the surface follows.
///
/// Thread-safe and cheap to share (`Arc<Core>`): every method takes `&self`.
pub struct Core {
    pub(crate) services: Services,
    pub(crate) settings: Arc<app_settings::SettingsHub>,
    pub(crate) secrets: Arc<dyn app_core::SecretStore>,
    pub(crate) reporter: Arc<dyn app_core::PlayReporter>,
    pub(crate) cache: TrackCache,
    /// The facade's single subscription to `Player::subscribe()`. One receiver, created
    /// once: a second one would split the snapshot stream between two readers and the
    /// listen watch would miss half of it.
    pub(crate) snapshots: Mutex<Receiver<PlayerState>>,
    pub(crate) sleep: Mutex<SleepTimerState>,
    pub(crate) watch: Mutex<ListenWatch>,
}

impl Core {
    /// The real wiring: `services` are the app's services (built from `tidal-api`,
    /// `playback` and `app-store` on a desktop, from the same crates plus the platform's
    /// audio sink on a phone), `config` is what only the host can supply.
    ///
    /// The settings' block list and AI choice are pushed into `Services::filter`
    /// immediately, so the very first catalog call already filters the way the user's
    /// file says it should.
    pub fn new(config: CoreConfig, services: Services) -> Self {
        let core = Self {
            snapshots: Mutex::new(services.player.subscribe()),
            services,
            settings: config.settings,
            secrets: config.secrets,
            reporter: config.reporter,
            cache: TrackCache::default(),
            sleep: Mutex::new(SleepTimerState::new()),
            watch: Mutex::new(ListenWatch::new()),
        };
        core.apply_filter();
        core
    }

    /// The current settings document.
    pub fn settings(&self) -> Settings {
        self.settings.current()
    }

    /// The host's secret store, for whatever needs one. The facade never reads a secret
    /// itself: it holds the store so the integrations the platform starts (scrobbling,
    /// phase 8e) get the same one the rest of the app was built with, instead of each
    /// shell wiring its own.
    pub fn secret_store(&self) -> Arc<dyn app_core::SecretStore> {
        self.secrets.clone()
    }

    /// The live catalog filter: the block list, the "prefer clean" choice and the AI
    /// rule, as the settings currently say.
    pub(crate) fn filter(&self) -> CatalogFilter {
        self.services.filter.current()
    }

    /// Rebuilds the catalog filter from the settings and pushes it into
    /// `Services::filter`, which is what every later catalog call reads.
    pub(crate) fn apply_filter(&self) {
        self.services
            .filter
            .set(self.settings.current().catalog_filter());
    }

    /// Drops the tracks that may not be *played* (blocked, or AI-tagged while AI tracks
    /// are off) and remembers what is left. The list filter in `FilteredCatalog` has
    /// already removed blocked tracks; this is the second, stricter level decision D4
    /// asks for on anything playable.
    pub(crate) fn playable(&self, tracks: Vec<Track>) -> Vec<Track> {
        let filter = self.filter();
        let kept = tracks
            .into_iter()
            .filter(|track| filter.allows_playing(track))
            .collect();
        self.cache.remember(kept)
    }

    /// The sleep timer as a shell shows it, plus the countdown.
    pub(crate) fn sleep_state(&self, state: &PlayerState) -> (SleepTimer, Option<u64>) {
        let timer = self.lock_sleep();
        let remaining = timer
            .remaining(crate::pump::tick_of(state, std::time::Instant::now()))
            .map(|remaining| remaining.as_secs());
        (SleepTimer::from_mode(timer.mode()), remaining)
    }

    /// A snapshot of the player right now, without waiting for the next push.
    pub fn player_state(&self) -> PlayerSnapshot {
        let state = self.services.player.state();
        let (timer, remaining) = self.sleep_state(&state);
        PlayerSnapshot::build(&state, timer, remaining)
    }

    /// How much the network side has had to wait since the player started, for a
    /// diagnostics screen — the counterpart to a host's own audio-sink underrun count.
    /// All zero for a fake player, which has no network source to report on.
    pub fn network_stats(&self) -> crate::dto::NetworkStats {
        self.services.player.network_stats().into()
    }

    /// How much the local track cache (D17/phase 22b) currently holds, for the Storage
    /// row and a diagnostics screen. All zero for a fake player, which has no cache of
    /// its own.
    pub fn audio_cache_usage(&self) -> crate::dto::AudioCacheUsage {
        crate::dto::AudioCacheUsage {
            usage_bytes: self.services.player_settings.audio_cache_usage_bytes(),
            entry_count: self.services.player_settings.audio_cache_entry_count() as u64,
            hits: self.services.player_settings.audio_cache_hits(),
            misses: self.services.player_settings.audio_cache_misses(),
        }
    }

    pub(crate) fn lock_sleep(&self) -> MutexGuard<'_, SleepTimerState> {
        match self.sleep.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    /// Resolves a track id the caller handed in. Only ids some earlier call returned
    /// are resolvable — see [`TrackCache`].
    pub(crate) fn track(&self, id: &str) -> Result<Track, FacadeError> {
        self.cache
            .get(&app_core::TrackId::new(id))
            .ok_or_else(|| FacadeError::TrackNotLoaded { id: id.to_string() })
    }
}
