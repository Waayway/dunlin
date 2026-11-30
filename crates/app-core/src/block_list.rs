use std::collections::BTreeSet;

use crate::{Album, Artist, ArtistId, Track, TrackId};

/// The artists and tracks the user never wants to hear again.
///
/// A set of ids and nothing else: the names shown on the settings page are persisted
/// next to them (`BlockedArtist`/`BlockedTrack`), because a list of bare ids would be
/// impossible to unblock from. Blocking an artist blocks every track of theirs, which is
/// why `allows_track` checks both sets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlockList {
    artists: BTreeSet<ArtistId>,
    tracks: BTreeSet<TrackId>,
}

impl BlockList {
    pub fn new(
        artists: impl IntoIterator<Item = ArtistId>,
        tracks: impl IntoIterator<Item = TrackId>,
    ) -> Self {
        Self {
            artists: artists.into_iter().collect(),
            tracks: tracks.into_iter().collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.artists.is_empty() && self.tracks.is_empty()
    }

    pub fn block_artist(&mut self, id: ArtistId) {
        self.artists.insert(id);
    }

    pub fn unblock_artist(&mut self, id: &ArtistId) {
        self.artists.remove(id);
    }

    pub fn block_track(&mut self, id: TrackId) {
        self.tracks.insert(id);
    }

    pub fn unblock_track(&mut self, id: &TrackId) {
        self.tracks.remove(id);
    }

    pub fn blocks_artist(&self, id: &ArtistId) -> bool {
        self.artists.contains(id)
    }

    pub fn blocks_track_id(&self, id: &TrackId) -> bool {
        self.tracks.contains(id)
    }

    /// False for a blocked track and for any track of a blocked artist.
    pub fn allows_track(&self, track: &Track) -> bool {
        !self.blocks_track_id(&track.id) && !self.blocks_artist(&track.artist_id)
    }

    /// An album by a blocked artist is hidden too: leaving it on a shelf that leads to a
    /// page with no playable track on it would read as a bug.
    pub fn allows_album(&self, album: &Album) -> bool {
        !self.blocks_artist(&album.artist_id)
    }

    pub fn allows_artist(&self, artist: &Artist) -> bool {
        !self.blocks_artist(&artist.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_fixtures::{album, artist, track};

    #[test]
    fn an_empty_list_allows_everything() {
        let list = BlockList::default();
        assert!(list.is_empty());
        assert!(list.allows_track(&track("t1", "Sea Fog", "a1", false)));
        assert!(list.allows_album(&album("al1", "Tide Lines", "a1", false)));
        assert!(list.allows_artist(&artist("a1", "Amber Static")));
    }

    #[test]
    fn a_blocked_artist_blocks_their_tracks_albums_and_the_artist() {
        let mut list = BlockList::default();
        list.block_artist(ArtistId::new("a1"));
        assert!(!list.allows_track(&track("t1", "Sea Fog", "a1", false)));
        assert!(!list.allows_album(&album("al1", "Tide Lines", "a1", false)));
        assert!(!list.allows_artist(&artist("a1", "Amber Static")));
        assert!(list.allows_track(&track("t2", "Sea Fog", "a2", false)));
    }

    #[test]
    fn a_blocked_track_blocks_only_that_track() {
        let mut list = BlockList::default();
        list.block_track(TrackId::new("t1"));
        assert!(!list.allows_track(&track("t1", "Sea Fog", "a1", false)));
        assert!(list.allows_track(&track("t2", "Harbor Lights", "a1", false)));
        assert!(list.allows_album(&album("al1", "Tide Lines", "a1", false)));
    }

    #[test]
    fn unblocking_restores_what_was_blocked() {
        let mut list = BlockList::new([ArtistId::new("a1")], [TrackId::new("t1")]);
        list.unblock_artist(&ArtistId::new("a1"));
        list.unblock_track(&TrackId::new("t1"));
        assert!(list.is_empty());
        assert!(list.allows_track(&track("t1", "Sea Fog", "a1", false)));
    }

    #[test]
    fn blocking_twice_is_the_same_as_blocking_once() {
        let mut list = BlockList::default();
        list.block_artist(ArtistId::new("a1"));
        list.block_artist(ArtistId::new("a1"));
        list.unblock_artist(&ArtistId::new("a1"));
        assert!(list.is_empty(), "one unblock must undo a repeated block");
    }
}
