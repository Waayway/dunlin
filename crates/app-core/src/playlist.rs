use crate::{ImageSource, PlaylistId, TrackId};

#[derive(Debug, Clone, PartialEq)]
pub struct Playlist {
    pub id: PlaylistId,
    pub name: String,
    pub track_ids: Vec<TrackId>,
    pub cover: Option<ImageSource>,
    /// A display name, never a raw TIDAL user id — `None` when no name could be had
    /// (no "By ..." line should be shown in that case).
    pub creator: Option<String>,
    pub track_count: u32,
    pub description: Option<String>,
}
