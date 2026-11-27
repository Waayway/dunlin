use crate::{AlbumId, ArtistId, ImageId, Quality};

#[derive(Debug, Clone, PartialEq)]
pub struct Album {
    pub id: AlbumId,
    pub title: String,
    pub artist_id: ArtistId,
    pub artist_name: String,
    pub release_year: Option<u16>,
    pub track_count: u32,
    pub cover: Option<ImageId>,
    pub explicit: bool,
    pub quality: Quality,
}
