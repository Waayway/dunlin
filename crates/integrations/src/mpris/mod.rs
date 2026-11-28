//! An MPRIS2 server: media keys and desktop widgets (GNOME Shell, KDE Plasma,
//! `playerctl`) drive the app's `Player` through D-Bus.
//!
//! The layering keeps D-Bus out of the logic: `snapshot` maps a `PlayerState` to a plain
//! `MprisSnapshot`, `diff` turns two snapshots into the properties that changed, and
//! `command` plans what an incoming MPRIS method should do to the player. Those three are
//! pure and unit-tested. Only `iface` and `server` touch zbus.

mod apply;
mod art;
mod command;
mod config;
mod diff;
mod error;
mod iface;
mod iface_player;
mod iface_root;
mod metadata;
mod runner;
mod server;
mod snapshot;
mod track_path;

pub use apply::apply;
pub use art::{ArtUrlSource, NoArtUrls, TidalCoverArt};
pub use command::{MprisCommand, PlayerAction, plan};
pub use config::MprisConfig;
pub use error::MprisError;
pub use iface::MprisPlayer;
pub use runner::CommandRunner;
pub use server::{MprisHandle, start};
pub use snapshot::MprisSnapshot;
pub use track_path::{NO_TRACK_PATH, track_path};
