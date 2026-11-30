//! The app's persisted, non-secret settings: one versioned JSON file, a `SettingsStore`
//! trait over it (`FileStore` for real, `MemoryStore` for tests), and a watch-style hub
//! the UI, the theme and the player all subscribe to so a change reaches every one of
//! them without the settings page knowing who is listening.
//!
//! Deliberately *not* part of `app-store`: that crate's concern is secrets (the OS
//! keyring plus a 0600 session-blob fallback) and it drags `keyring`/secret-service into
//! anything that depends on it. These settings are not secret, they are versioned and
//! migrated, and `app-ui` has to read them — so they get their own crate, one concern
//! each, per the workspace's layout rule. Tokens never belong in here.

mod atomic_write;
mod error;
mod file_store;
mod hub;
mod memory_store;
mod migrate;
mod now_playing_tab;
mod queue_snapshot;
mod settings;
mod shortcut_overrides;
mod store;
mod theme_choice;
mod track_sorts;

pub use error::SettingsError;
pub use file_store::{FileStore, settings_path};
pub use hub::SettingsHub;
pub use memory_store::MemoryStore;
pub use migrate::{CURRENT_VERSION, migrate};
pub use now_playing_tab::NowPlayingTab;
pub use queue_snapshot::{MAX_SNAPSHOT_TRACKS, QueueSnapshot, SnapshotTrack};
pub use settings::{DEFAULT_IMAGE_CACHE_MB, IMAGE_CACHE_MB_CHOICES, Settings};
pub use shortcut_overrides::ShortcutOverrides;
pub use store::SettingsStore;
pub use theme_choice::ThemeChoice;
pub use track_sorts::TrackSorts;
