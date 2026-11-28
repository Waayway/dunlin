mod catalog;
mod data;
mod fake_queue;
mod image_loader;
mod integrations;
mod library;
mod play_reporter;
mod player;
mod player_settings;
mod runtime;
mod session;
mod sim;
mod stream_resolver;

use std::sync::Arc;

use app_core::{LoginState, Services};

pub use catalog::FakeCatalog;
pub use data::{build_albums, build_artists, build_playlists, build_tracks};
pub use image_loader::image_loader;
pub use integrations::{FakeIntegrations, FakeIntegrationsState};
pub use library::FakeLibrary;
pub use play_reporter::NoopPlayReporter;
pub use player::{FakePlayer, PlayerSim};
pub use player_settings::{AppliedSettings, FakeDevices, FakePlayerSettings};
pub use runtime::ImmediateRuntime;
pub use session::FakeSession;
pub use sim::Sim;
pub use stream_resolver::FakeStreamResolver;

/// A `Services` built entirely from fakes, `LoggedIn` by default (so `--fake` mode looks
/// like phase 0). Pass a different `LoginState` to drive another login screen, e.g. for
/// screenshots.
pub fn services() -> Services {
    services_with_login_state(LoginState::LoggedIn {
        user: "Fake User".to_string(),
    })
}

pub fn services_with_login_state(state: LoginState) -> Services {
    services_with_login_state_and_sim(state, Sim::default())
}

/// Same as [`services_with_login_state`], but with the catalog/library's simulated
/// network behavior (delay, forced failure) set explicitly — see `Sim`.
pub fn services_with_login_state_and_sim(state: LoginState, sim: Sim) -> Services {
    Services {
        catalog: Arc::new(FakeCatalog::with_sim(sim)),
        library: Arc::new(FakeLibrary::with_sim(sim)),
        player: Arc::new(FakePlayer::new()),
        session: Arc::new(FakeSession::with_state(state)),
        background: Arc::new(ImmediateRuntime),
        resolver: Arc::new(FakeStreamResolver::new()),
        images: image_loader(),
        player_settings: Arc::new(FakePlayerSettings::new()),
        devices: Arc::new(FakeDevices::new()),
        integrations: Arc::new(FakeIntegrations::default()),
    }
}
