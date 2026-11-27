use std::future::Future;

use crate::{Album, AlbumId, Artist, ArtistId, CoreError, Playlist, PlaylistId, Track};

#[derive(Debug, Clone, Default)]
pub struct SearchResults {
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
}

#[derive(Debug, Clone)]
pub struct AlbumDetail {
    pub album: Album,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone)]
pub struct ArtistDetail {
    pub artist: Artist,
    pub albums: Vec<Album>,
}

#[derive(Debug, Clone)]
pub struct PlaylistDetail {
    pub playlist: Playlist,
    pub tracks: Vec<Track>,
}

/// A titled row of albums, e.g. for a home-page shelf.
#[derive(Debug, Clone)]
pub struct AlbumRow {
    pub title: String,
    pub albums: Vec<Album>,
}

/// Read access to the TIDAL catalog: search and browse albums, artists and playlists.
pub trait Catalog: Send + Sync {
    fn search(&self, query: &str) -> impl Future<Output = Result<SearchResults, CoreError>> + Send;
    fn album(&self, id: &AlbumId) -> impl Future<Output = Result<AlbumDetail, CoreError>> + Send;
    fn artist(&self, id: &ArtistId)
    -> impl Future<Output = Result<ArtistDetail, CoreError>> + Send;
    fn playlist(
        &self,
        id: &PlaylistId,
    ) -> impl Future<Output = Result<PlaylistDetail, CoreError>> + Send;
    fn home(&self) -> impl Future<Output = Result<Vec<AlbumRow>, CoreError>> + Send;
}
