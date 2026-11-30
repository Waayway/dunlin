use app_core::ImageKind;

use super::{COVER, Track};

#[derive(Debug, Clone, PartialEq)]
pub struct Playlist {
    pub id: String,
    pub title: String,
    /// A display name, never a raw TIDAL user id; `None` when none could be had, in
    /// which case no "By ..." line should be shown.
    pub creator_name: Option<String>,
    pub track_count: u32,
    pub description: Option<String>,
    pub cover_url: Option<String>,
}

/// A playlist page: the playlist and its tracks, already filtered.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistDetail {
    pub playlist: Playlist,
    pub tracks: Vec<Track>,
}

impl From<app_core::Playlist> for Playlist {
    fn from(playlist: app_core::Playlist) -> Self {
        Self {
            id: playlist.id.as_str().to_string(),
            title: playlist.name,
            creator_name: playlist.creator,
            track_count: playlist.track_count,
            description: playlist.description,
            cover_url: playlist
                .cover
                .map(|cover| cover.url(COVER, ImageKind::Playlist)),
        }
    }
}
