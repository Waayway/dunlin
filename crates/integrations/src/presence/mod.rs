//! Discord rich presence: "listening to X by Y", with an elapsed or remaining time bar.
//!
//! `activity` turns a `PlayerState` into what should be shown (pure, unit-tested),
//! `backend` is the seam over Discord's IPC, `discord` implements it with the
//! `discord-rich-presence` crate, and `service` runs it on a thread that reconnects with
//! backoff when Discord is not running.
//!
//! Only `discord` is platform code: there is no desktop Discord client to talk to on
//! Android, so that module (and the `discord-rich-presence` dependency) is absent there.

mod activity;
mod backend;
#[cfg(not(target_os = "android"))]
mod discord;
mod error;
mod service;

pub use activity::{PresenceActivity, PresenceUpdate, Timestamps, activity};
pub use backend::PresenceBackend;
#[cfg(not(target_os = "android"))]
pub use discord::{DiscordBackend, app_id_from_env};
pub use error::PresenceError;
pub use integration_config::{PresenceConfig, TimestampMode};
pub use service::{PresenceHandle, PresenceService, start};
