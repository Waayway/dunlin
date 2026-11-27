use crate::{AlbumId, ArtistId};

#[derive(Debug, Clone, PartialEq)]
pub struct Album {
    pub id: AlbumId,
    pub title: String,
    pub artist_id: ArtistId,
    pub artist_name: String,
    pub year: u16,
    pub track_count: u32,
}
