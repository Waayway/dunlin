//! Diagnoses real-account catalog problems: restores the session saved by
//! `examples/login.rs`, then prints (never a token) the signed-in user's display
//! name and country, the home page's section titles, a search's result counts, and
//! the first found album's title and track count.
//!
//! Run with a search term: `cargo run --example catalog_probe -- "artist name"`.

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
        }
        None => println!("No albums in the search results to probe album() with."),
    }

    Ok(())
}
