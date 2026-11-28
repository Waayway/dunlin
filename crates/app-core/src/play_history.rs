use crate::{AlbumId, ArtistId, BoxFuture, CoreError, ImageId, Play, RecordedPlay, TrackId};

/// One page of "recently played", newest first.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RecentPlays {
    /// Case-insensitive substring match over title, artist and album. Empty matches all.
    pub filter: String,
    pub limit: u32,
    pub offset: u32,
}

/// A track in the "most played" list, with how many times it was played in the period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopTrack {
    pub track: TrackId,
    pub title: String,
    pub artist_id: ArtistId,
    pub artist_name: String,
    pub album_id: AlbumId,
    pub album_title: String,
    pub cover: Option<ImageId>,
    pub plays: u32,
}

/// An artist in the "most played" list, counted over every play of their tracks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopArtist {
    pub artist: ArtistId,
    pub name: String,
    pub plays: u32,
}

/// The local, private play history: what this machine has actually listened to.
///
/// Nothing here goes to TIDAL — that is `PlayReporter`'s job. Same object-safe,
/// boxed-future shape as the other services, so the UI holds it as
/// `Arc<dyn PlayHistory>` and loads from it through the same `Loadable` path.
pub trait PlayHistory: Send + Sync {
    fn record(&self, play: Play) -> BoxFuture<'_, Result<(), CoreError>>;
    fn recent(&self, query: RecentPlays) -> BoxFuture<'_, Result<Vec<RecordedPlay>, CoreError>>;
    /// Most played tracks with a `played_at` at or after `since_unix`, most plays first.
    fn top_tracks(
        &self,
        since_unix: u64,
        limit: u32,
    ) -> BoxFuture<'_, Result<Vec<TopTrack>, CoreError>>;
    /// Most played artists over the same period.
    fn top_artists(
        &self,
        since_unix: u64,
        limit: u32,
    ) -> BoxFuture<'_, Result<Vec<TopArtist>, CoreError>>;
    /// Drops one recorded play; an unknown id is a no-op.
    fn delete(&self, id: i64) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Drops the whole history.
    fn clear(&self) -> BoxFuture<'_, Result<(), CoreError>>;
}
