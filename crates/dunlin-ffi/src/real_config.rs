use dunlin_core::dto::Quality;

/// What the platform tells the core about itself when it builds a real one.
///
/// Everything here is non-secret and the platform's to answer. The TIDAL session is
/// **not** here: it comes out of the [`SecretStoreCallback`](crate::SecretStoreCallback)
/// the constructor also takes, so no token, code or password ever crosses this boundary
/// as a config field.
///
/// Paths are `String` rather than a path type because UniFFI has none; they are passed to
/// `std::path::PathBuf` untouched, so on Android `Context.getFilesDir().getAbsolutePath()`
/// is exactly the right thing to send.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CoreConfig {
    /// Durable, app-private storage: the settings file and the play-history database go
    /// here. On Android, `Context.getFilesDir()`. Never a cache directory — the system may
    /// empty that one between writes.
    pub files_dir: String,
    /// Disposable storage: the cover-art cache and the measured-loudness cache. On
    /// Android, `Context.getCacheDir()`. Losing it costs a re-download, nothing more.
    pub cache_dir: String,
    /// Durable, app-private storage for the local track cache (D17/phase 22b). On
    /// Android, `Context.getNoBackupFilesDir()` — chosen over `files_dir` so a cached
    /// track is excluded from the OS's own backup the same way a setting kept there
    /// would not be, and over `cache_dir` because the system may empty that one without
    /// asking.
    pub audio_cache_dir: String,
    /// The shell's own version string, e.g. `"0.1.0-phase9g-staging"`. Reported back
    /// through [`CoreInfo`] for a diagnostics screen, so a copied diagnostics block says
    /// which build produced it. It does **not** reach TIDAL: the HTTP user agent belongs
    /// to the `tidlers` dependency and there is no seam to set it (see the phase 9g
    /// report).
    pub app_version: String,
    /// What to call this device, e.g. `"Pixel 8"`. Same deal as `app_version`: kept and
    /// reported, not sent — TIDAL's device-code flow as `tidlers` implements it carries no
    /// device name.
    pub device_name: String,
    /// The streaming quality a **fresh install** starts at. Ignored once there is a
    /// settings file: the user's saved choice wins, which is why this is `default_`.
    pub default_quality: Quality,
    /// Whether AI-generated tracks may be played on a fresh install (decision D4).
    /// Ignored once there is a settings file, for the same reason.
    pub allow_ai_tracks: bool,
}

/// What a real core chose while it was being built, for a diagnostics screen.
///
/// Every field is something the owner's phone is the only place to find out, and nothing
/// here is a secret or a piece of user data.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CoreInfo {
    /// Echoed from [`CoreConfig::app_version`].
    pub app_version: String,
    /// Echoed from [`CoreConfig::device_name`].
    pub device_name: String,
    /// `false` when the settings directory could not be created: the app runs and forgets
    /// the user's choices at exit.
    pub settings_persisted: bool,
    /// `false` when the play-history database could not be opened: the history page stays
    /// empty and nothing is recorded.
    pub history_persisted: bool,
    /// `false` when the cover cache could not be opened: covers stay placeholders.
    pub images_cached: bool,
    /// Which certificate authorities HTTPS trusts — `"bundled"` (the compiled-in Mozilla
    /// set, which is what Android uses) or `"platform"`. See `app_http`.
    pub tls_root_store: String,
    /// How many authorities that is. A zero here would make every network call fail in a
    /// way that looks exactly like no signal.
    pub tls_root_count: u32,
}
