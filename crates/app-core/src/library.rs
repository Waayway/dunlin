use crate::{Album, Artist, BoxFuture, CoreError, Playlist, Track, TrackId};

/// The signed-in user's own collection: favorites and playlists.
pub trait Library: Send + Sync {
    fn favorite_tracks(&self) -> BoxFuture<'_, Result<Vec<Track>, CoreError>>;
    fn favorite_albums(&self) -> BoxFuture<'_, Result<Vec<Album>, CoreError>>;
    fn favorite_artists(&self) -> BoxFuture<'_, Result<Vec<Artist>, CoreError>>;
    fn playlists(&self) -> BoxFuture<'_, Result<Vec<Playlist>, CoreError>>;
    fn add_favorite_track(&self, id: TrackId) -> BoxFuture<'_, Result<(), CoreError>>;
    fn remove_favorite_track(&self, id: TrackId) -> BoxFuture<'_, Result<(), CoreError>>;
}
