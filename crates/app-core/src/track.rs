use crate::{AlbumId, ArtistId, ImageId, Quality, TrackDuration, TrackId};

#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub id: TrackId,
    pub title: String,
    pub artist_id: ArtistId,
    pub artist_name: String,
    pub album_id: AlbumId,
    pub album_title: String,
    pub track_number: u32,
    pub duration: TrackDuration,
    pub quality: Quality,
    pub explicit: bool,
    pub cover: Option<ImageId>,
}
