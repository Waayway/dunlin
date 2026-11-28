//! Desktop integrations for Dunlin: MPRIS, scrobbling (ListenBrainz, Last.fm) and
//! Discord rich presence.
//!
//! Every integration consumes the app's existing player seam — `app_core::Player`'s
//! `state()` snapshot and `subscribe()` stream — and calls the same trait back when it
//! controls playback. Nothing here knows about gpui or about TIDAL beyond `app-core`.
//!
//! A missing service (no D-Bus session bus, no Discord, no network, no token) is never a
//! panic: `start` returns a handle whose parts log at warn/debug and retry with backoff.

mod backoff;
mod config;
mod error;
#[cfg(test)]
mod http_testing;
pub mod lastfm;
pub mod listenbrainz;
pub mod mpris;
pub mod presence;
mod runner;
pub mod scrobble;
mod secrets;
mod status;
mod toggles;
mod window;

pub use backoff::Backoff;
pub use config::IntegrationsConfig;
pub use error::IntegrationError;
pub use runner::{Integrations, IntegrationsHandle};
pub use secrets::{MemorySecretStore, SecretError, SecretStore, keys};
pub use status::{IntegrationState, IntegrationStatus};
pub use toggles::{apply_toggles, toggles_of};
pub use window::{IgnoreWindowControl, WindowControl};
