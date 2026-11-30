use app_core::ImageKind;

use super::{COVER, Quality, Track};

#[derive(Debug, Clone, PartialEq)]
pub struct Album {
    pub id: String,
    pub title: String,
    pub artist_id: String,
    pub artist_name: String,
    pub release_year: Option<u32>,
    pub track_count: u32,
    pub quality: Quality,
    pub explicit: bool,
    /// TIDAL's "wholly AI-generated" album label; the AI filter drops these from the
    /// home feed while AI tracks are off (decision D4).
    pub ai: bool,
    pub cover_url: Option<String>,
}

/// An album page: the album and its tracks, already filtered.
#[derive(Debug, Clone, PartialEq)]
pub struct AlbumDetail {
    pub album: Album,
    pub tracks: Vec<Track>,
}

impl From<app_core::Album> for Album {
    fn from(album: app_core::Album) -> Self {
        Self {
            id: album.id.as_str().to_string(),
            title: album.title,
            artist_id: album.artist_id.as_str().to_string(),
            artist_name: album.artist_name,
            release_year: album.release_year.map(u32::from),
            track_count: album.track_count,
            quality: album.quality.into(),
            explicit: album.explicit,
            ai: album.ai,
            cover_url: album
                .cover
                .map(|cover| cover.url(COVER, ImageKind::Standard)),
        }
    }
}
