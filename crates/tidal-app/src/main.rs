mod stub_services;
mod tokio_bridge;

use std::sync::Arc;

use app_core::{LoginState, Services, Session};
use app_ui::{AppShell, Theme};
use clap::Parser;
use gpui::{App, AppContext, Application, Focusable, WindowOptions};
use gpui_platform::current_platform;
use tokio_bridge::TokioRuntimeBridge;

/// `tidal-app --fake` (default for screenshots) runs entirely on in-memory fakes: no
/// network, no account, no keyring/filesystem session. Default (real) mode restores a
/// saved session if there is one, otherwise shows the login screen; catalog pages show
/// "Not available yet" until phase 1b wires up real data.
#[derive(Parser)]
struct Cli {
    /// Fakes only: no network, no account, no disk/keyring access.
    #[arg(long)]
    fake: bool,
    /// Fakes only: start the fake session in this state instead of logged in. One of
    /// logged-out, awaiting-browser, awaiting-device-code, failed, logged-in.
    #[arg(long, value_name = "NAME")]
    fake_login_state: Option<String>,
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
/// the 0600-file fallback, and "not available yet" stand-ins for Catalog/Library/Player
/// until phase 1b. Restoring is local-only (no network — see `tidal-api`'s `restore`), so
/// doing it here before the window opens does not risk blocking on the network; a
/// successful restore kicks off a country-code refresh as a detached background task.
fn real_services(bridge: Arc<TokioRuntimeBridge>) -> Services {
    let store = app_store::open_default_store(
        "tidal-app",
        "tidal-session",
        "com",
        "tidal-app",
        "tidal-app",
    )
    .unwrap_or_else(|_| Box::new(app_store::MemoryStore::new()));
    let session = Arc::new(tidal_api::TidalSession::new(Arc::from(store)));
    let _ = pollster::block_on(session.restore());
    if matches!(session.state(), LoginState::LoggedIn { .. }) {
        let session = session.clone();
        bridge.spawn_detached(Box::pin(async move {
            let _ = session.refresh_country_code().await;
        }));
    }

    Services {
        catalog: Arc::new(stub_services::NotAvailableCatalog),
        library: Arc::new(stub_services::NotAvailableLibrary),
        player: Arc::new(stub_services::NotAvailablePlayer),
        session,
        background: bridge,
    }
}

fn main() {
    let cli = Cli::parse();

    Application::with_platform(current_platform(false)).run(move |cx: &mut App| {
        cx.set_global(Theme::default());

        let (services, catalog_available) = if cli.fake {
            let state = cli
                .fake_login_state
                .as_deref()
                .map(parse_fake_login_state)
                .unwrap_or(LoginState::LoggedIn {
                    user: "Fake User".to_string(),
                });
            (app_fakes::services_with_login_state(state), true)
        } else {
            let bridge = Arc::new(TokioRuntimeBridge::start());
            (real_services(bridge), false)
        };

        let window = cx.open_window(WindowOptions::default(), |window, cx| {
            let shell = cx.new(|cx| AppShell::new(services, catalog_available, cx));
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
