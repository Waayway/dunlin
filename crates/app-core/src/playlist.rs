use crate::{ImageId, PlaylistId, TrackId};

#[derive(Debug, Clone, PartialEq)]
pub struct Playlist {
    pub id: PlaylistId,
    pub name: String,
    pub track_ids: Vec<TrackId>,
    pub cover: Option<ImageId>,
    pub creator: String,
    pub track_count: u32,
    pub description: Option<String>,
}
