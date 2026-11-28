use crate::{
    Album, AlbumId, Artist, ArtistId, BoxFuture, CoreError, Playlist, PlaylistId, Track, TrackId,
};

/// The signed-in user's own collection: favorites and playlists.
pub trait Library: Send + Sync {
    fn favorite_tracks(&self) -> BoxFuture<'_, Result<Vec<Track>, CoreError>>;
    fn favorite_albums(&self) -> BoxFuture<'_, Result<Vec<Album>, CoreError>>;
    fn favorite_artists(&self) -> BoxFuture<'_, Result<Vec<Artist>, CoreError>>;
    fn playlists(&self) -> BoxFuture<'_, Result<Vec<Playlist>, CoreError>>;
    fn add_favorite_track(&self, id: TrackId) -> BoxFuture<'_, Result<(), CoreError>>;
    fn remove_favorite_track(&self, id: TrackId) -> BoxFuture<'_, Result<(), CoreError>>;
    fn add_favorite_album(&self, id: AlbumId) -> BoxFuture<'_, Result<(), CoreError>>;
    fn remove_favorite_album(&self, id: AlbumId) -> BoxFuture<'_, Result<(), CoreError>>;
    fn add_favorite_artist(&self, id: ArtistId) -> BoxFuture<'_, Result<(), CoreError>>;
    fn remove_favorite_artist(&self, id: ArtistId) -> BoxFuture<'_, Result<(), CoreError>>;
    fn add_favorite_playlist(&self, id: PlaylistId) -> BoxFuture<'_, Result<(), CoreError>>;
    fn remove_favorite_playlist(&self, id: PlaylistId) -> BoxFuture<'_, Result<(), CoreError>>;

    /// Creates a playlist owned by the signed-in user and returns it, so a caller can
    /// add tracks to it without re-listing every playlist first.
    fn create_playlist(
        &self,
        title: String,
        description: String,
        public: bool,
    ) -> BoxFuture<'_, Result<Playlist, CoreError>>;
    fn add_tracks_to_playlist(
        &self,
        playlist: PlaylistId,
        tracks: Vec<TrackId>,
    ) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Removes one entry *by position*, not by track id: TIDAL's own endpoint is
    /// index-based, and a playlist may hold the same track more than once.
    fn remove_track_from_playlist(
        &self,
        playlist: PlaylistId,
        index: usize,
    ) -> BoxFuture<'_, Result<(), CoreError>>;
    fn delete_playlist(&self, playlist: PlaylistId) -> BoxFuture<'_, Result<(), CoreError>>;
}
