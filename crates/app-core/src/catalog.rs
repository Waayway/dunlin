use crate::{
    Album, AlbumId, Artist, ArtistId, BoxFuture, CoreError, HomeSection, Playlist, PlaylistId,
    Track,
};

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
    pub top_tracks: Vec<Track>,
}

#[derive(Debug, Clone)]
pub struct PlaylistDetail {
    pub playlist: Playlist,
    pub tracks: Vec<Track>,
}

/// Read access to the TIDAL catalog: search and browse albums, artists and playlists.
///
/// Methods take owned ids/strings (not `&str`/`&AlbumId`) and return a boxed future tied
/// only to `&self`'s lifetime, which is what makes this trait object-safe (`Arc<dyn
/// Catalog>`); RPITIT (`impl Future<...>`) cannot be used in a `dyn` trait.
pub trait Catalog: Send + Sync {
    fn search(&self, query: String) -> BoxFuture<'_, Result<SearchResults, CoreError>>;
    fn album(&self, id: AlbumId) -> BoxFuture<'_, Result<AlbumDetail, CoreError>>;
    fn artist(&self, id: ArtistId) -> BoxFuture<'_, Result<ArtistDetail, CoreError>>;
    fn playlist(&self, id: PlaylistId) -> BoxFuture<'_, Result<PlaylistDetail, CoreError>>;
    fn home(&self) -> BoxFuture<'_, Result<Vec<HomeSection>, CoreError>>;
    /// A small, first-page-only fetch of a playlist's tracks — enough to find distinct
    /// cover art for a mosaic without loading the whole playlist. Used by
    /// `playlist_cover` (`app-ui`) when a playlist carries no cover of its own and only
    /// the playlist object (not its tracks) is already in hand, e.g. a sidebar row or a
    /// playlist card.
    fn playlist_preview_tracks(
        &self,
        id: PlaylistId,
    ) -> BoxFuture<'_, Result<Vec<Track>, CoreError>>;
}
