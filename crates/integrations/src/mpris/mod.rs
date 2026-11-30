//! An MPRIS2 server: media keys and desktop widgets (GNOME Shell, KDE Plasma,
//! `playerctl`) drive the app's `Player` through D-Bus.
//!
//! The layering keeps D-Bus out of the logic: `snapshot` maps a `PlayerState` to a plain
//! `MprisSnapshot`, `diff` turns two snapshots into the properties that changed, and
//! `command` plans what an incoming MPRIS method should do to the player. Those three are
//! pure and unit-tested. Only `iface`, `server`, `diff` and `metadata` touch zbus, and
//! those four are the ones behind the `mpris` cfg (build.rs: Linux and the BSDs): the pure
//! half stays, so `IntegrationError::Mpris` and the status table compile everywhere and
//! neither the Android nor the macOS nor the Windows crate graph reaches `zbus`.

#[cfg(not(mpris))]
mod absent_handle;
mod apply;
mod command;
#[cfg(mpris)]
mod diff;
mod error;
#[cfg(mpris)]
mod iface;
#[cfg(mpris)]
mod iface_player;
#[cfg(mpris)]
mod iface_root;
#[cfg(mpris)]
mod metadata;
mod runner;
#[cfg(mpris)]
mod server;
mod snapshot;
mod track_path;

#[cfg(not(mpris))]
pub use absent_handle::MprisHandle;
pub use apply::apply;
pub use command::{MprisCommand, PlayerAction, plan};
pub use error::MprisError;
#[cfg(mpris)]
pub use iface::MprisPlayer;
pub use integration_config::MprisConfig;
pub use runner::CommandRunner;
#[cfg(mpris)]
pub use server::{MprisHandle, start};
pub use snapshot::MprisSnapshot;
pub use track_path::{NO_TRACK_PATH, track_path};
