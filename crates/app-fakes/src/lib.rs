mod catalog;
mod data;
mod library;
mod player;
mod session;

use std::sync::Arc;

use app_core::Services;

pub use catalog::FakeCatalog;
pub use data::{build_albums, build_artists, build_playlists, build_tracks};
pub use library::FakeLibrary;
pub use player::FakePlayer;
pub use session::FakeSession;

/// A `Services` built entirely from fakes, `LoggedIn` by default (so `--fake` mode looks
/// like phase 0). Use `FakeSession::with_state(..)` directly and build a `Services` by
/// hand to drive a different login screen (e.g. for screenshots).
pub fn services() -> Services {
    Services {
        catalog: Arc::new(FakeCatalog),
        library: Arc::new(FakeLibrary::new()),
        player: Arc::new(FakePlayer::new()),
        session: Arc::new(FakeSession::new()),
    }
}
