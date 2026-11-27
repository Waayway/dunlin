use std::future::Future;

use crate::{Album, CoreError, Playlist, Track, TrackId};

/// The signed-in user's own collection: favorites and playlists.
pub trait Library: Send + Sync {
    fn favorite_tracks(&self) -> impl Future<Output = Result<Vec<Track>, CoreError>> + Send;
    fn favorite_albums(&self) -> impl Future<Output = Result<Vec<Album>, CoreError>> + Send;
    fn playlists(&self) -> impl Future<Output = Result<Vec<Playlist>, CoreError>> + Send;
    fn add_favorite_track(
        &self,
        id: &TrackId,
    ) -> impl Future<Output = Result<(), CoreError>> + Send;
    fn remove_favorite_track(
        &self,
        id: &TrackId,
    ) -> impl Future<Output = Result<(), CoreError>> + Send;
}
