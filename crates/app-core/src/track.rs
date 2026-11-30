use crate::{AlbumId, ArtistId, ImageId, Quality, TrackDuration, TrackId, TrackMeta};

#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub id: TrackId,
    pub title: String,
    pub artist_id: ArtistId,
    pub artist_name: String,
    pub album_id: AlbumId,
    pub album_title: String,
    pub track_number: u32,
    /// Which disc of the album this track is on (TIDAL's `volumeNumber`), 1 for a
    /// single-disc album. Shown as a "disc-track" prefix on the album page only when
    /// the album actually has more than one disc.
    pub disc_number: u32,
    pub duration: TrackDuration,
    pub quality: Quality,
    pub explicit: bool,
    /// TIDAL's own "wholly AI-generated" label (`track.ai` in the v1 catalogue JSON).
    /// Defaults to `false` wherever the source can't tell us either way.
    pub ai: bool,
    pub cover: Option<ImageId>,
    /// The sortable extras (popularity, date added, release year) the payload this track
    /// came from may or may not have carried; `TrackMeta::default()` where it did not.
    pub meta: TrackMeta,
}
