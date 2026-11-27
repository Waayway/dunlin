//! Runs the device-code login flow in the terminal: prints the link and code, waits for
//! the user to approve it on another device, then prints the display name (never the
//! tokens) and saves the session through `app_store`.
//!
//! The lead runs this with the owner, on a machine with a real TIDAL account and
//! network access — neither is available on the agent host that wrote this file.

use std::sync::Arc;

use app_core::{LoginState, Session};
use tidal_api::TidalSession;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let store = app_store::open_default_store(
        "tidal-app",
        "tidal-session",
        "com",
        "tidal-app",
        "tidal-app",
    )?;
    let session = TidalSession::new(Arc::from(store));

    session
        .start_device_login()
        .await
        .map_err(|err| format!("could not start device login: {err}"))?;

    match session.state() {
        LoginState::AwaitingDeviceCode { url, user_code } => {
            println!("Visit: {url}");
            println!("Code:  {user_code}");
            println!("Waiting for you to approve it...");
        }
        other => {
            return Err(format!("unexpected state after start_device_login: {other:?}").into());
        }
    }

    session
        .poll_device_login()
        .await
        .map_err(|err| format!("login did not complete: {err}"))?;

    match session.state() {
        LoginState::LoggedIn { user } => println!("Logged in as: {user}"),
        other => return Err(format!("unexpected state after poll_device_login: {other:?}").into()),
    }

    println!("Session saved.");
    Ok(())
}
