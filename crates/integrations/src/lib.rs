//! Integrations for Dunlin: MPRIS, scrobbling (ListenBrainz, Last.fm) and Discord rich
//! presence.
//!
//! MPRIS (D-Bus) and Discord (desktop IPC) are `cfg(not(target_os = "android"))`: the
//! phone's equivalent is `MediaSessionService` (phase 9b), so on Android those two report
//! themselves disabled and the rest of the crate — scrobbling, the status table, the pure
//! snapshot/activity logic — compiles and works unchanged.
//!
//! Every integration consumes the app's existing player seam — `app_core::Player`'s
//! `state()` snapshot and `subscribe()` stream — and calls the same trait back when it
//! controls playback. Nothing here knows about gpui or about TIDAL beyond `app-core`.
//!
//! A missing service (no D-Bus session bus, no Discord, no network, no token) is never a
//! panic: `start` returns a handle whose parts log at warn/debug and retry with backoff.

pub mod art;
pub mod awake;
mod backoff;
mod error;
mod handle;
#[cfg(test)]
mod http_testing;
pub mod lastfm;
pub mod listenbrainz;
pub mod mpris;
pub mod presence;
mod runner;
pub mod scrobble;
mod secrets;
mod starters;
mod status;
mod status_hub;
mod window;

pub use art::{ArtUrlSource, NoArtUrls, TidalCoverArt};
pub use backoff::Backoff;
pub use error::IntegrationError;
pub use handle::IntegrationsHandle;
pub use integration_config::IntegrationsConfig;
pub use runner::Integrations;
pub use secrets::{MemorySecretStore, SecretError, SecretStore, keys};
pub use status::{IntegrationState, IntegrationStatus};
pub use status_hub::StatusHub;
pub use window::{IgnoreWindowControl, WindowControl};
