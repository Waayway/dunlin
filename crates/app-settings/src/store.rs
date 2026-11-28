use crate::error::SettingsError;
use crate::queue_snapshot::QueueSnapshot;
use crate::settings::Settings;

/// Where settings live. Mirrors `app_store::SessionStore`'s shape (one trait, a real
/// file implementation and an in-memory one for tests) but over a typed, versioned
/// document rather than an opaque secret blob.
///
/// `load` cannot fail: a missing file means defaults and a corrupt one means defaults
/// plus a `.bak` copy, because refusing to start over an unreadable preferences file
/// would be worse than starting with the defaults. Only `save` reports errors, and the
/// settings page shows them.
pub trait SettingsStore: Send + Sync {
    fn load(&self) -> Settings;
    fn save(&self, settings: &Settings) -> Result<(), SettingsError>;

    /// The queue the app was last closed with, if one was saved and is still readable.
    /// A separate document from `Settings`: it changes on every track, it is disposable,
    /// and a corrupt one must not cost the user their preferences.
    fn load_queue(&self) -> Option<QueueSnapshot>;
    fn save_queue(&self, snapshot: &QueueSnapshot) -> Result<(), SettingsError>;
    fn clear_queue(&self) -> Result<(), SettingsError>;
}
