use super::{Album, Artist, Playlist, Track};

/// The signed-in user's own collection.
///
/// `LibraryPage` and not `Library`: the generated Kotlin lives in one file alongside
/// JNA's own `Library` interface, and a record of that name shadows it — the bindings
/// then do not compile at all (`return type mismatch: expected 'com.sun.jna.Library'`).
/// `Collection` is no better (`kotlin.collections.Collection`). The Android domain keeps
/// its own `Library`; the adapter maps this onto it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LibraryPage {
    pub favorite_tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
    pub playlists: Vec<Playlist>,
}
