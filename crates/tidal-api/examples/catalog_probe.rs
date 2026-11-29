//! Diagnoses real-account catalog problems: restores the session saved by
//! `examples/login.rs`, then prints (never a token) the signed-in user's display
//! name and country, the home page's section titles, a search's result counts, and
//! the first found album's title and track count.
//!
//! Also turns on `tidlers`' own request debug flag (`TidalClient::set_debug_mode`),
//! which writes every raw API response body to `.debug_output_pretty.json` in the
//! current directory. tidal-api's typed mapping (`crates/tidal-api/src/mapping/*`)
//! always reports `ai: false` today because none of the `tidlers` 0.6.0 structs it
//! deserializes into carry TIDAL's "ai"/"isAI" field (see the phase 6h report) — this
//! is how to check, against a real account, whether TIDAL's live response actually
//! has the field our typed layer is silently dropping.
//!
//! Run with a search term: `cargo run --example catalog_probe -- "artist name"`.
//! After it finishes, `.debug_output_pretty.json` holds the last response made (the
//! found album's detail call): `grep -n '"ai"\|"isAI"' .debug_output_pretty.json`.

use std::sync::Arc;

use app_core::{Catalog, LoginState, Session};
use tidal_api::{TidalCatalog, TidalSession};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let term = std::env::args()
        .nth(1)
        .ok_or("usage: catalog_probe <search term>")?;

    let store =
        app_store::open_default_store("dunlin", "tidal-session", "com", "dunlin", "dunlin")?;
    let session = TidalSession::new(Arc::from(store));

    session
        .restore()
        .await
        .map_err(|err| format!("could not restore the saved session: {err}"))?;
    session
        .refresh_country_code()
        .await
        .map_err(|err| format!("could not refresh the country code: {err}"))?;

    match session.state() {
        LoginState::LoggedIn { user } => println!("Signed in as: {user}"),
        other => return Err(format!("no usable session to probe with: {other:?}").into()),
    }

    let catalog = TidalCatalog::new(session.handle());

    let handle = session.handle();
    let mut debug_client = handle.snapshot();
    debug_client.set_debug_mode(true);
    handle.replace(debug_client);

    let sections = catalog
        .home()
        .await
        .map_err(|err| format!("home() failed: {err}"))?;
    println!("Home sections: {}", sections.len());
    for section in &sections {
        println!("  - {} ({} items)", section.title, section.items.len());
    }

    let results = catalog
        .search(term.clone())
        .await
        .map_err(|err| format!("search({term:?}) failed: {err}"))?;
    println!(
        "Search {term:?}: {} tracks, {} albums, {} artists",
        results.tracks.len(),
        results.albums.len(),
        results.artists.len()
    );

    match results.albums.first() {
        Some(album) => {
            let detail = catalog
                .album(album.id.clone())
                .await
                .map_err(|err| format!("album({}) failed: {err}", album.id))?;
            println!(
                "First album: {} ({} tracks)",
                detail.album.title,
                detail.tracks.len()
            );
            match std::fs::read_to_string(".debug_output_pretty.json") {
                Ok(raw) => {
                    let has_ai_field = raw.contains("\"ai\"") || raw.contains("\"isAI\"");
                    println!(
                        "Raw album response written to .debug_output_pretty.json ({} bytes); contains an \"ai\"/\"isAI\" field: {has_ai_field}",
                        raw.len()
                    );
                }
                Err(err) => {
                    println!("Could not read .debug_output_pretty.json: {err}");
                }
            }
        }
        None => println!("No albums in the search results to probe album() with."),
    }

    Ok(())
}
