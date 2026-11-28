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
}
