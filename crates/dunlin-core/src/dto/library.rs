use super::{Album, Artist, Playlist, Track};

/// The signed-in user's own collection.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Library {
    pub favorite_tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
    pub playlists: Vec<Playlist>,
}
