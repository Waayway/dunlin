mod tokio_bridge;

use std::sync::Arc;

use app_core::{LoginState, QualityPreference, Services, Session};
use app_ui::{AppShell, Theme};
use audio_engine::sink::CpalSink;
use clap::Parser;
use gpui::{App, AppContext, Application, Focusable, WindowOptions};
use gpui_platform::current_platform;
use tokio_bridge::TokioRuntimeBridge;

/// `dunlin --fake` (default for screenshots) runs entirely on in-memory fakes: no
/// network, no account, no keyring/filesystem session. Default (real) mode restores a
/// saved session if there is one, otherwise shows the login screen; catalog and
/// library pages then load real TIDAL data once signed in.
#[derive(Parser)]
struct Cli {
    /// Fakes only: no network, no account, no disk/keyring access.
    #[arg(long)]
    fake: bool,
    /// Fakes only: start the fake session in this state instead of logged in. One of
    /// logged-out, awaiting-browser, awaiting-device-code, failed, logged-in.
    #[arg(long, value_name = "NAME")]
    fake_login_state: Option<String>,
    /// Fakes only, hidden: delay every fake catalog/library call by this many
    /// milliseconds, for screenshotting the Loading state.
    #[arg(long, value_name = "MS", hide = true)]
    fake_delay_ms: Option<u64>,
    /// Fakes only, hidden: fail every fake catalog/library call, for screenshotting
    /// the error + Retry state.
    #[arg(long, hide = true)]
    fake_fail: bool,
    /// Fakes only, hidden: start the fake player already showing an error, for
    /// screenshotting the player bar's dismissible error line.
    #[arg(long, hide = true)]
    fake_player_error: bool,
    /// Fakes only, hidden: start the fake player already buffering, for screenshotting
    /// the player bar's buffering indicator.
    #[arg(long, hide = true)]
    fake_player_buffering: bool,
    /// Force a theme instead of following the system appearance: dark, light or
    /// system (default). Mainly for screenshots, where the headless display has no
    /// real desktop appearance setting to follow.
    #[arg(long, value_name = "NAME", default_value = "system")]
    theme: ThemeArg,
}

#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum ThemeArg {
    Dark,
    Light,
    System,
}

fn parse_fake_login_state(name: &str) -> LoginState {
    match name {
        "logged-out" => LoginState::LoggedOut,
        "awaiting-browser" => LoginState::AwaitingBrowser {
            url: "https://login.tidal.com/authorize?fake=1".to_string(),
        },
        "awaiting-device-code" => LoginState::AwaitingDeviceCode {
            url: "https://link.tidal.com/FAKE".to_string(),
            user_code: "FAKE-CODE".to_string(),
        },
        "failed" => LoginState::Failed {
            reason: "fake failure for screenshots".to_string(),
        },
        "logged-in" => LoginState::LoggedIn {
            user: "Fake User".to_string(),
        },
        other => {
            eprintln!(
                "unknown --fake-login-state {other:?}; want one of logged-out, \
                 awaiting-browser, awaiting-device-code, failed, logged-in"
            );
            std::process::exit(2);
        }
    }
}

/// Builds the real (non-fake) services: a `TidalSession` restored from the OS keyring or
/// the 0600-file fallback, `TidalCatalog`/`TidalLibrary`/`TidalStreamResolver`/
/// `TidalPlayReporter` sharing its `ClientHandle` (so a token the session obtains is
/// immediately visible to all of them), and a `playback::EnginePlayer` over a real
/// `CpalSink`. Restoring is local-only (no network — see `tidal-api`'s `restore`), so
/// doing it here before the window opens does not risk blocking on the network; a
/// successful restore kicks off a country-code refresh as a detached background task.
fn real_services(bridge: Arc<TokioRuntimeBridge>) -> Services {
    let store = app_store::open_default_store("dunlin", "tidal-session", "com", "dunlin", "dunlin")
        .unwrap_or_else(|_| Box::new(app_store::MemoryStore::new()));
    let session = Arc::new(tidal_api::TidalSession::new(Arc::from(store)));
    let _ = pollster::block_on(session.restore());
    if matches!(session.state(), LoginState::LoggedIn { .. }) {
        let session = session.clone();
        bridge.spawn_detached(Box::pin(async move {
            let _ = session.refresh_country_code().await;
        }));
    }

    let handle = session.handle();
    let resolver: Arc<dyn app_core::StreamResolver> =
        Arc::new(tidal_api::TidalStreamResolver::new(handle.clone()));
    let reporter: Arc<dyn app_core::PlayReporter> = Arc::new(tidal_api::TidalPlayReporter::new(
        handle.clone(),
        bridge.handle(),
    ));
    let player: Arc<dyn app_core::Player> = Arc::new(playback::EnginePlayer::new(
        |device_name: Option<&str>| {
            Box::new(CpalSink::with_device(device_name.map(str::to_string)))
                as Box<dyn audio_engine::sink::AudioSink>
        },
        resolver.clone(),
        reporter,
        bridge.clone(),
        QualityPreference::default(),
    ));
    let images: Arc<dyn app_core::ImageLoader> =
        match app_images::real_loader("com", "dunlin", "dunlin") {
            Ok(loader) => Arc::new(loader),
            Err(_) => Arc::new(app_images::NullImageLoader),
        };
    // A history that will not open is not worth refusing to start over: the page then
    // stays empty and nothing is recorded.
    let history: Arc<dyn app_core::PlayHistory> =
        match app_history::SqliteHistory::in_app_data_dir("com", "dunlin", "dunlin") {
            Ok(store) => Arc::new(store),
            Err(err) => {
                eprintln!("the play history is unavailable: {err}");
                Arc::new(app_history::NoopPlayHistory)
            }
        };

    Services {
        catalog: Arc::new(tidal_api::TidalCatalog::new(handle.clone())),
        library: Arc::new(tidal_api::TidalLibrary::new(handle.clone())),
        player,
        session,
        background: bridge,
        resolver,
        images,
        lyrics: Arc::new(tidal_api::TidalLyrics::new(handle)),
        history,
    }
}

/// Starts recording plays into the local history. The handle is leaked on purpose: the
/// recorder lives exactly as long as the process, and there is no shutdown hook to hand
/// it to (dropping it here would stop the thread immediately).
fn start_history_recorder(services: &Services) {
    match app_history::start(services.player.clone(), services.history.clone()) {
        Ok(handle) => std::mem::forget(handle),
        Err(err) => eprintln!("the play history is not being recorded: {err}"),
    }
}

fn main() {
    let cli = Cli::parse();

    let theme_arg = cli.theme;

    Application::with_platform(current_platform(false)).run(move |cx: &mut App| {
        cx.set_global(match theme_arg {
            ThemeArg::Dark => Theme::dark(),
            ThemeArg::Light => Theme::light(),
            // Corrected to the window's actual appearance as soon as it opens, below.
            ThemeArg::System => Theme::dark(),
        });

        let services = if cli.fake {
            let state = cli
                .fake_login_state
                .as_deref()
                .map(parse_fake_login_state)
                .unwrap_or(LoginState::LoggedIn {
                    user: "Fake User".to_string(),
                });
            let sim = app_fakes::Sim {
                delay: cli.fake_delay_ms.map(std::time::Duration::from_millis),
                fail: cli.fake_fail,
            };
            let mut services = app_fakes::services_with_login_state_and_sim(state, sim);
            if cli.fake_player_buffering || cli.fake_player_error {
                services.player = Arc::new(app_fakes::FakePlayer::with_sim(app_fakes::PlayerSim {
                    buffering: cli.fake_player_buffering,
                    error: cli
                        .fake_player_error
                        .then(|| "simulated player error (--fake-player-error)".to_string()),
                }));
            }
            services
        } else {
            let bridge = Arc::new(TokioRuntimeBridge::start());
            real_services(bridge)
        };
        start_history_recorder(&services);

        let window = cx.open_window(WindowOptions::default(), move |window, cx| {
            if theme_arg == ThemeArg::System {
                cx.set_global(Theme::for_appearance(window.appearance()));
                window
                    .observe_window_appearance(|window, cx| {
                        cx.set_global(Theme::for_appearance(window.appearance()));
                        window.refresh();
                    })
                    .detach();
            }

            let shell = cx.new(|cx| AppShell::new(services, cx));
            let focus_handle = shell.read(cx).focus_handle(cx);
            window.focus(&focus_handle, cx);
            shell
        });

        if let Err(err) = window {
            eprintln!("failed to open window: {err}");
            cx.quit();
        }
    });
}
