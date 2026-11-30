//! Probes TIDAL's real hosts with the exact HTTPS policy Android uses (the bundled Mozilla
//! roots), prints the FULL error chain of every failure, then starts a device-code login
//! through the same injected client. It needs the network and no TIDAL account (starting a
//! device login only needs the public client id), and it is never run by `cargo test`.
//!
//! `cargo run -p tidal-api --example android_roots_probe`

use std::sync::Arc;

use app_core::{LoginState, Session};
use app_http::{RootStore, client_builder_with};
use app_store::MemoryStore;
use tidal_api::{HostOpensBrowser, TidalSession};

/// `reqwest`'s `Display` shows only the outermost layer ("error sending request"); the
/// cause (a certificate, a socket, a name lookup) is in `source()`.
fn chain(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut next = error.source();
    while let Some(source) = next {
        text.push_str(" <- ");
        text.push_str(&source.to_string());
        next = source.source();
    }
    text
}

async fn probe(label: &str, roots: RootStore) {
    let client = match client_builder_with(roots, &[]).and_then(|b| {
        b.build()
            .map_err(|e| app_http::HttpError::Client(e.to_string()))
    }) {
        Ok(client) => client,
        Err(error) => {
            println!("[{label}] could not even build the client: {error}");
            return;
        }
    };
    for url in [
        "https://auth.tidal.com/v1/oauth2/device_authorization",
        "https://api.tidal.com/v1/",
        "https://login.tidal.com/",
    ] {
        match client.get(url).send().await {
            Ok(response) => println!("[{label}] {url} -> HTTP {}", response.status()),
            Err(error) => println!("[{label}] {url} -> FAILED: {}", chain(&error)),
        }
    }
}

#[tokio::main]
async fn main() {
    println!(
        "bundled roots: {} certificates\n",
        app_http::bundled_root_count()
    );
    probe("bundled (Android policy)", RootStore::Bundled).await;
    println!();
    probe("platform (this host)", RootStore::Platform).await;

    println!("\n-- device login through the injected bundled client --");
    match tidal_api::install_http_client() {
        Ok(outcome) => {
            println!("install_http_client on this host: {outcome:?} (NotNeeded on Linux)")
        }
        Err(error) => println!("install_http_client failed: {error}"),
    }
    let bundled = client_builder_with(RootStore::Bundled, &[]).and_then(|b| {
        b.build()
            .map_err(|e| app_http::HttpError::Client(e.to_string()))
    });
    match bundled {
        Ok(client) => match tidlers::set_http_client(client) {
            Ok(()) => println!("injected the bundled-roots client into tidlers"),
            Err(_) => println!("a client was already installed"),
        },
        Err(error) => println!("could not build the bundled client: {error}"),
    }
    let session =
        TidalSession::with_browser_opener(Arc::new(MemoryStore::new()), Box::new(HostOpensBrowser));
    match session.start_device_login().await {
        Ok(()) => match session.state() {
            LoginState::AwaitingDeviceCode { url, user_code } => {
                println!("OK: device code {user_code} at {url}")
            }
            other => println!("unexpected state {other:?}"),
        },
        Err(error) => println!("start_device_login FAILED: {error}"),
    }
}
