use crate::{Album, Artist, Playlist};

/// One item in a home-page shelf. Tracks, mixes and videos are not modeled yet (skipped
/// by the catalog with a `tracing::debug!` when encountered).
#[derive(Debug, Clone, PartialEq)]
pub enum HomeItem {
    Album(Album),
    Playlist(Playlist),
    Artist(Artist),
}

/// A titled shelf of home-page items, e.g. "New Releases" or "Mixed for you".
#[derive(Debug, Clone, PartialEq)]
pub struct HomeSection {
    pub title: String,
    pub items: Vec<HomeItem>,
}
