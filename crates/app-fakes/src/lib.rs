mod catalog;
mod data;
mod fake_queue;
mod favorite_script;
mod history;
mod image_loader;
mod integrations;
mod library;
mod lyrics;
mod play_reporter;
mod player;
mod player_settings;
mod radio;
mod runtime;
mod session;
mod sim;
mod stream_resolver;

use std::sync::Arc;

use app_core::{FilterState, FilteredCatalog, LoginState, Services};

pub use catalog::FakeCatalog;
pub use data::{
    build_albums, build_artists, build_playlists, build_tracks, set_long_playlist_track_count,
};
pub use favorite_script::FavoriteScript;
pub use history::fake_history;
pub use image_loader::image_loader;
pub use integrations::{FakeIntegrations, FakeIntegrationsState};
pub use library::FakeLibrary;
pub use lyrics::FakeLyrics;
pub use play_reporter::NoopPlayReporter;
pub use player::{FakePlayer, PlayerSim};
pub use player_settings::{AppliedSettings, FakeDevices, FakePlayerSettings};
pub use radio::FakeRadio;
pub use runtime::ImmediateRuntime;
pub use session::FakeSession;
pub use sim::Sim;
pub use stream_resolver::FakeStreamResolver;

/// Now, in Unix seconds — the only clock reading in the fakes, and only so the sample
/// play history is laid out relative to today rather than to a frozen date.
fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or_default()
}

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
    // The fake catalog is wrapped in the same `FilteredCatalog` the real one is, so
    // `--fake` mode (and every screenshot) exercises the block list and the "prefer
    // clean" setting rather than a path only the real build takes.
    let filter = Arc::new(FilterState::default());
    Services {
        catalog: FilteredCatalog::wrap(Arc::new(FakeCatalog::with_sim(sim)), filter.clone()),
        library: Arc::new(FakeLibrary::with_sim(sim)),
        player: Arc::new(FakePlayer::new()),
        session: Arc::new(FakeSession::with_state(state)),
        background: Arc::new(ImmediateRuntime),
        resolver: Arc::new(FakeStreamResolver::new()),
        images: image_loader(),
        lyrics: Arc::new(FakeLyrics::with_sim(sim)),
        history: fake_history(unix_now()),
        player_settings: Arc::new(FakePlayerSettings::new()),
        devices: Arc::new(FakeDevices::new()),
        integrations: Arc::new(FakeIntegrations::default()),
        radio: Arc::new(FakeRadio::with_sim(sim)),
        filter,
    }
}
