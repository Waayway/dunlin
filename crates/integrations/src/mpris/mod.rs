//! An MPRIS2 server: media keys and desktop widgets (GNOME Shell, KDE Plasma,
//! `playerctl`) drive the app's `Player` through D-Bus.
//!
//! The layering keeps D-Bus out of the logic: `snapshot` maps a `PlayerState` to a plain
//! `MprisSnapshot`, `diff` turns two snapshots into the properties that changed, and
//! `command` plans what an incoming MPRIS method should do to the player. Those three are
//! pure and unit-tested. Only `iface`, `server`, `diff` and `metadata` touch zbus, and
//! those four are the ones `cfg`-ed out on Android (phase 8a): the pure half stays, so
//! `IntegrationError::Mpris` and the status table compile everywhere and the shared crate
//! graph never reaches `zbus`.

#[cfg(target_os = "android")]
mod android_handle;
mod apply;
mod command;
#[cfg(not(target_os = "android"))]
mod diff;
mod error;
#[cfg(not(target_os = "android"))]
mod iface;
#[cfg(not(target_os = "android"))]
mod iface_player;
#[cfg(not(target_os = "android"))]
mod iface_root;
#[cfg(not(target_os = "android"))]
mod metadata;
mod runner;
#[cfg(not(target_os = "android"))]
mod server;
mod snapshot;
mod track_path;

#[cfg(target_os = "android")]
pub use android_handle::MprisHandle;
pub use apply::apply;
pub use command::{MprisCommand, PlayerAction, plan};
pub use error::MprisError;
#[cfg(not(target_os = "android"))]
pub use iface::MprisPlayer;
pub use integration_config::MprisConfig;
pub use runner::CommandRunner;
#[cfg(not(target_os = "android"))]
pub use server::{MprisHandle, start};
pub use snapshot::MprisSnapshot;
pub use track_path::{NO_TRACK_PATH, track_path};
