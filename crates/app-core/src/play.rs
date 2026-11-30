use crate::{AlbumId, ArtistId, ImageId, PlayContext, Quality, Track, TrackDuration, TrackId};

/// One play worth keeping in the local history: enough of the track to render a row and
/// navigate from it without a catalog round trip, plus when it happened and how much of
/// it was actually listened to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Play {
    pub track: TrackId,
    pub title: String,
    pub artist_id: ArtistId,
    pub artist_name: String,
    pub album_id: AlbumId,
    pub album_title: String,
    pub cover: Option<ImageId>,
    /// The track's own length and nominal quality, kept so a history row can be played
    /// again exactly as it was without a catalog round trip ([`Play::to_track`]).
    pub duration: TrackDuration,
    pub quality: Quality,
    /// When the play started, in Unix seconds.
    pub played_at: u64,
    /// Seconds of the track actually played, not wall-clock time (pauses and seeks do
    /// not count — see [`crate::ListenWatch`]).
    pub listened_secs: u64,
    pub context: PlayContext,
}

impl Play {
    /// The track this was a play of, good enough to queue and play again: everything the
    /// player and the player bar read is stored, except the track number (which only an
    /// album listing shows).
    pub fn to_track(&self) -> Track {
        Track {
            meta: Default::default(),
            id: self.track.clone(),
            title: self.title.clone(),
            artist_id: self.artist_id.clone(),
            artist_name: self.artist_name.clone(),
            album_id: self.album_id.clone(),
            album_title: self.album_title.clone(),
            track_number: 0,
            disc_number: 1,
            duration: self.duration,
            quality: self.quality,
            explicit: false,
            ai: false,
            cover: self.cover.clone(),
        }
    }
}

/// A [`Play`] as it came back out of the store, with the row id a delete needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedPlay {
    pub id: i64,
    pub play: Play,
}
