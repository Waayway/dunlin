mod albums;
mod artists;
mod playlists;
mod tracks;

pub use albums::build_albums;
pub use artists::build_artists;
pub use playlists::{build_many_playlists, build_playlists, set_long_playlist_track_count};
pub use tracks::build_tracks;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_counts_match_the_brief() {
        assert_eq!(build_tracks().len(), 40);
        assert_eq!(build_albums().len(), 8);
        assert_eq!(build_artists().len(), 6);
        assert_eq!(build_playlists().len(), 9);
    }

    #[test]
    fn every_track_belongs_to_a_known_album_and_artist() {
        let albums = build_albums();
        let artists = build_artists();
        for track in build_tracks() {
            assert!(albums.iter().any(|a| a.id == track.album_id));
            assert!(artists.iter().any(|a| a.id == track.artist_id));
        }
    }

    #[test]
    fn every_playlist_track_id_exists_in_the_catalog() {
        let tracks = build_tracks();
        for playlist in build_playlists() {
            for track_id in &playlist.track_ids {
                assert!(
                    tracks.iter().any(|t| &t.id == track_id),
                    "playlist {} references unknown track {track_id}",
                    playlist.name
                );
            }
        }
    }
}
