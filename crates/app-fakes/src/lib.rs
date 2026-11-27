mod catalog;
mod data;
mod library;
mod player;

pub use catalog::FakeCatalog;
pub use data::{build_albums, build_artists, build_playlists, build_tracks};
pub use library::FakeLibrary;
pub use player::FakePlayer;
