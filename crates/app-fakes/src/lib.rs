mod catalog;
mod data;
mod library;
mod player;
mod runtime;
mod session;

use std::sync::Arc;

use app_core::{LoginState, Services};

pub use catalog::FakeCatalog;
pub use data::{build_albums, build_artists, build_playlists, build_tracks};
pub use library::FakeLibrary;
pub use player::FakePlayer;
pub use runtime::ImmediateRuntime;
pub use session::FakeSession;

/// A `Services` built entirely from fakes, `LoggedIn` by default (so `--fake` mode looks
/// like phase 0). Pass a different `LoginState` to drive another login screen, e.g. for
/// screenshots.
pub fn services() -> Services {
    services_with_login_state(LoginState::LoggedIn {
        user: "Fake User".to_string(),
    })
}

pub fn services_with_login_state(state: LoginState) -> Services {
    Services {
        catalog: Arc::new(FakeCatalog),
        library: Arc::new(FakeLibrary::new()),
        player: Arc::new(FakePlayer::new()),
        session: Arc::new(FakeSession::with_state(state)),
        background: Arc::new(ImmediateRuntime),
    }
}
