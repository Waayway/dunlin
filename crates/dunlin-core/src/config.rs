use std::sync::Arc;

use app_core::{PlayReporter, SecretStore};
use app_settings::SettingsHub;

/// What the platform brings to [`Core::new`](crate::Core::new) that `Services` does not.
///
/// `Services` is the set of traits the app is written against; this is the three things
/// only the *host* can answer. Keeping them apart is what lets Android hand over a
/// Keystore-backed `SecretStore` and a `MediaSessionService`-driven player while every
/// other field stays identical to the desktop's.
pub struct CoreConfig {
    /// The persisted, non-secret settings, already loaded from wherever they live
    /// (`FileStore` on a desktop, the app's private directory on a phone,
    /// `MemoryStore` in a test).
    pub settings: Arc<SettingsHub>,
    /// Where the small secrets go: the OS keyring on a desktop, the Android Keystore or
    /// the Apple Keychain through a callback interface on mobile (phase 8e). The facade
    /// never reads one: it only hands it to whatever needs one, which is why it is
    /// stored and not consumed here.
    pub secrets: Arc<dyn SecretStore>,
    /// Where finished listens are reported — TIDAL's own play reporting, and the
    /// scrobblers behind it. [`Core::pump`](crate::Core::pump) is what calls it, once
    /// per listen, from the same `ListenWatch` the local history is written from.
    pub reporter: Arc<dyn PlayReporter>,
}
