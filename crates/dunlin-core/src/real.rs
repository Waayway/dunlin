//! The real wiring: a whole app over TIDAL, with the platform's own directories, secret
//! store, audio output and background runtime handed in.
//!
//! This is the mobile twin of `crates/dunlin`'s `real_services`, and it is deliberately
//! *here* rather than in `dunlin-ffi`: the facade crate is the one that already knows how
//! to assemble `Services`, it carries no `uniffi` and no platform code, and a desktop
//! shell could be rebuilt on it. `dunlin-ffi` supplies the four things only a host can
//! answer ([`RealParts`]) and nothing else.
//!
//! What this does *not* do, on purpose: start the local history recorder (the platform
//! owns that thread's lifetime), restore a saved queue (the Android resume store does it
//! through the player, phase 9d), or start any desktop integration. Scrobblers are off —
//! see [`RealParts::reporter`].

use std::path::PathBuf;
use std::sync::Arc;

use app_core::{
    FilterState, FilteredCatalog, LoginState, PlayReporter, PlayerSettings, SecretStore, Services,
};
use app_settings::{Settings, SettingsHub};
use audio_engine::sink::AudioSink;

use crate::config::CoreConfig as FacadeConfig;
use crate::core::Core;
use crate::error::FacadeError;
use crate::no_devices::NoDevices;

/// How the engine builds an audio output. The `Option<&str>` is a device name, which a
/// platform with no enumerable devices ignores; the engine calls it again on a device
/// change, so it has to be callable more than once.
pub type SinkFactory = Box<dyn Fn(Option<&str>) -> Box<dyn AudioSink> + Send + 'static>;

/// Where the app's files go, and what it tells TIDAL it is.
///
/// All three directories are the platform's to choose. On Android, `files_dir` and
/// `cache_dir` are `Context.getFilesDir()` and `Context.getCacheDir()`, and
/// `audio_cache_dir` is `Context.getNoBackupFilesDir()`; on a desktop they are whatever
/// `directories::ProjectDirs` resolves (which is what `crates/dunlin` passes). Nothing
/// here is a secret: the session lives in the secret store, not in a field.
pub struct RealDirs {
    /// Durable, app-private storage: the settings file, the play-history database. Never
    /// a cache directory — the system may empty that one mid-write.
    pub files_dir: PathBuf,
    /// Disposable storage: the cover-art cache and the measured-loudness cache. Losing it
    /// costs a re-download and a re-measurement, nothing else.
    pub cache_dir: PathBuf,
    /// Durable, app-private storage for the local track cache (D17/phase 22b), kept
    /// apart from `files_dir`: on Android this is `noBackupFilesDir`, which is also
    /// excluded from the OS's own backup, so a cached track is never copied to a cloud
    /// backup alongside the settings file and the play history.
    pub audio_cache_dir: PathBuf,
}

/// The platform's half of the real wiring.
pub struct RealParts {
    pub dirs: RealDirs,
    /// Where the TIDAL session blob and the scrobbler tokens live. On Android this is the
    /// Keystore, through `dunlin_ffi::SecretStoreCallback`.
    pub secrets: Arc<dyn SecretStore>,
    /// Where async work runs. `dunlin-ffi` passes its own `CoreRuntime`; a desktop passes
    /// its long-lived bridge.
    pub background: Arc<dyn app_core::BackgroundRuntime>,
    /// Builds the audio output. `dunlin-ffi` passes a factory over the foreign PCM sink;
    /// a test passes one over `audio_engine::NullSink`.
    pub sink_factory: SinkFactory,
    /// Where finished listens are reported. `app_core::NoPlayReporter`-shaped by default:
    /// `dunlin-ffi` passes `tidal_api::TidalPlayReporter` when it has a runtime handle to
    /// give it, and the Last.fm/ListenBrainz scrobblers stay **off** on mobile — they need
    /// a settings UI, two tokens and a queue thread that nothing on a phone has wired yet.
    pub reporter: Arc<dyn PlayReporter>,
    /// The TIDAL session, already constructed over `secrets`. It is the host's because
    /// only the host knows which `SessionStore` to put behind it, and because
    /// `dunlin-ffi` needs the same `ClientHandle` for the catalogue services.
    pub session: Arc<dyn app_core::Session>,
    /// The catalogue services, built from the session’s `ClientHandle` so a token the
    /// session obtains is immediately visible to all of them.
    pub catalog: CatalogServices,
    /// What a **fresh install** starts at. Applied only when there is no settings file
    /// yet; see [`RealDefaults`].
    pub defaults: RealDefaults,
}

/// The two choices a platform can seed a first run with.
///
/// They are defaults, not settings: once a settings file exists the user’s saved choice
/// wins, every time. Doing it the other way round would mean a shell silently resetting a
/// user’s quality on every start, which is the bug this comment exists to prevent.
pub struct RealDefaults {
    /// The stream-quality *preference*, not a track quality: `Max` means "the best this
    /// track offers".
    pub quality: app_core::QualityPreference,
    pub allow_ai_tracks: bool,
}

/// The four TIDAL services that share the session's client handle. Grouped because they
/// are built together or not at all, and because `Services` wants them in four different
/// fields.
pub struct CatalogServices {
    pub catalog: Arc<dyn app_core::Catalog>,
    pub library: Arc<dyn app_core::Library>,
    pub lyrics: Arc<dyn app_core::LyricsProvider>,
    pub radio: Arc<dyn app_core::RadioSource>,
    pub resolver: Arc<dyn app_core::StreamResolver>,
}

/// What the real wiring chose, so a caller can report it without guessing.
pub struct RealReport {
    /// `false` when the settings file could not be opened and this run will not remember
    /// changes.
    pub settings_persisted: bool,
    /// `false` when the play history could not be opened; the history page stays empty and
    /// nothing is recorded.
    pub history_persisted: bool,
    /// `false` when the cover cache could not be opened; covers fall back to placeholders.
    pub images_cached: bool,
    /// Whether a session was restored from the secret store, i.e. whether the shell should
    /// show a login screen. Restoring is local-only — no network call — so this is cheap
    /// and safe before the first frame.
    pub login: LoginState,
}

impl Core {
    /// The real app. Every fallible piece degrades rather than refusing to start, and
    /// [`RealReport`] says which ones did — a phone with a full disk should still play.
    ///
    /// The settings' block list and AI choice are applied by [`Core::new`] before the
    /// first catalogue call, exactly as on the desktop.
    pub fn real(parts: RealParts) -> Result<(Self, RealReport), FacadeError> {
        let settings_file = app_settings::FileStore::at(parts.dirs.files_dir.join("settings.json"));
        // The settings file is written lazily, so "can this run remember anything" is
        // answered here by making sure its directory exists.
        let settings_persisted = settings_file
            .path()
            .parent()
            .is_none_or(|parent| std::fs::create_dir_all(parent).is_ok());
        // Asked before `load`, because `load` is also what creates the file.
        let first_run = !settings_file.path().exists();
        let settings: Arc<SettingsHub> = Arc::new(SettingsHub::load(Box::new(settings_file)));
        if first_run {
            settings.update(|settings| {
                settings.quality = parts.defaults.quality;
                settings.allow_ai_tracks = parts.defaults.allow_ai_tracks;
            });
            // Written now rather than at the first change, so a shell that is killed
            // before the user touches anything starts the same way next time.
            let _ = settings.persist();
        }
        let current: Settings = settings.current();

        let (history, history_persisted) = real_history(&parts.dirs.files_dir);
        let (images, images_cached) =
            real_images(&parts.dirs.cache_dir, current.image_cache_bytes());

        // The measured-loudness cache is derived data under the cache directory, so a
        // failure costs one re-measurement per track and nothing more.
        let loudness: Arc<dyn app_core::LoudnessCache> =
            match app_loudness::FileCache::at(parts.dirs.cache_dir.join("loudness.json")) {
                Ok(cache) => Arc::new(cache),
                Err(error) => {
                    tracing::warn!(%error, "no loudness cache: tracks are measured on every play");
                    Arc::new(app_core::NoLoudnessCache)
                }
            };

        // A subdirectory of the platform's own cache dir (phase 22a): disposable, like
        // the cover and loudness caches above, and wiped here of any `.spool` file a
        // previous run never got to delete (a crash) before anything is played.
        let spool_dir = parts.dirs.cache_dir.join("spool");
        audio_engine::source::wipe_spool_dir(&spool_dir);

        // The local track cache (D17/phase 22b) is durable, unlike the spool above: it
        // lives under `audio_cache_dir` (Android's `noBackupFilesDir`), never cleared by
        // the OS without asking and excluded from its own backup — see
        // `RealDirs::audio_cache_dir`'s own doc comment.
        let audio_cache = Arc::new(audio_cache::AudioCache::open(
            parts.dirs.audio_cache_dir.join("audio-cache"),
            current.audio_cache.limit.bytes(),
        ));

        // Built before the player so the very same instances (not fresh ones) are what
        // an autoplay fetch (phase 25/D18) reads live — `filter` is also what
        // `Services::filter` holds, so a settings-page change reaches a fetch exactly
        // as it reaches the catalog.
        let filter = Arc::new(FilterState::new(current.catalog_filter()));

        // The saved settings are applied as the player is built rather than pushed in
        // afterwards, so the very first track resolves at the user's quality instead of at
        // the default and is levelled the way the user asked.
        let player = Arc::new(playback::EnginePlayer::with_output_rate_policy(
            parts.sink_factory,
            parts.catalog.resolver.clone(),
            parts.reporter.clone(),
            parts.background.clone(),
            current.quality,
            loudness,
            current.output_rate_policy,
            spool_dir,
            audio_cache,
            parts.catalog.radio.clone(),
            filter.clone(),
        ));
        let _ = player.set_replay_gain(current.replay_gain, current.effective_pre_amp_db());
        let _ = player.set_loudness_leveling(current.loudness_leveling, current.loudness_target);
        let _ = player.set_crossfade(current.crossfade_secs);
        player.set_buffer_ahead(current.buffer_ahead);
        player.set_audio_cache(current.audio_cache);
        player.set_autoplay(current.autoplay);
        let services = Services {
            catalog: FilteredCatalog::wrap(parts.catalog.catalog, filter.clone()),
            library: parts.catalog.library,
            player: player.clone(),
            session: parts.session.clone(),
            background: parts.background,
            resolver: parts.catalog.resolver,
            images,
            lyrics: parts.catalog.lyrics,
            history,
            player_settings: player,
            // The phone has no device list to offer: routing is the system's.
            devices: Arc::new(NoDevices),
            // No MPRIS, no Discord, no desktop presence on a phone.
            integrations: Arc::new(app_core::NoIntegrations),
            radio: parts.catalog.radio,
            filter,
        };
        let login = services.session.state();
        let core = Self::new(
            FacadeConfig {
                settings,
                secrets: parts.secrets,
                reporter: parts.reporter,
            },
            services,
        );
        Ok((
            core,
            RealReport {
                settings_persisted,
                history_persisted,
                images_cached,
                login,
            },
        ))
    }
}

/// The local play history, in the app's own durable directory. A store that will not open
/// is not worth refusing to start over: the page stays empty and nothing is recorded.
fn real_history(files_dir: &std::path::Path) -> (Arc<dyn app_core::PlayHistory>, bool) {
    match app_history::SqliteHistory::in_dir(files_dir) {
        Ok(store) => (Arc::new(store), true),
        Err(error) => {
            tracing::warn!(%error, "the play history is unavailable");
            (Arc::new(app_history::NoopPlayHistory), false)
        }
    }
}

/// The cover-art cache under the platform's cache directory, at the budget the user set.
fn real_images(
    cache_dir: &std::path::Path,
    max_bytes: u64,
) -> (Arc<dyn app_core::ImageLoader>, bool) {
    match app_images::real_loader_in(cache_dir, max_bytes) {
        Ok(loader) => (Arc::new(loader), true),
        Err(error) => {
            tracing::warn!(%error, "no cover cache: covers will show placeholders");
            (Arc::new(app_images::NullImageLoader), false)
        }
    }
}
