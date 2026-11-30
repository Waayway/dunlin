use app_core::ImageKind;

use super::{Album, COVER, Track};

#[derive(Debug, Clone, PartialEq)]
pub struct Artist {
    pub id: String,
    pub name: String,
    pub picture_url: Option<String>,
}

/// An artist page: the top tracks (filtered) and the discography.
#[derive(Debug, Clone, PartialEq)]
pub struct ArtistDetail {
    pub artist: Artist,
    pub top_tracks: Vec<Track>,
    pub albums: Vec<Album>,
}

impl From<app_core::Artist> for Artist {
    fn from(artist: app_core::Artist) -> Self {
        Self {
            id: artist.id.as_str().to_string(),
            name: artist.name,
            picture_url: artist
                .picture
                .map(|picture| picture.url(COVER, ImageKind::Standard)),
        }
    }
}
