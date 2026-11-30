use app_core::Track;

use crate::APP_NAME;

/// The window title: "Artist - Title" while a track is loaded (playing or paused),
/// `APP_NAME` ("Dunlin") otherwise — matches the "Artist - Title" convention this app's
/// own MPRIS metadata and the player bar's subtitle line already use, and gives a
/// taskbar/alt-tab entry something more useful than the app name alone while listening.
pub(crate) fn window_title(current_track: Option<&Track>) -> String {
    match current_track {
        Some(track) => format!("{} - {}", track.artist_name, track.title),
        None => APP_NAME.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use app_core::{AlbumId, ArtistId, Quality, TrackDuration, TrackId};

    use super::*;

    fn track(artist_name: &str, title: &str) -> Track {
        Track {
            meta: Default::default(),
            id: TrackId::new("t1"),
            title: title.to_string(),
            artist_id: ArtistId::new("a1"),
            artist_name: artist_name.to_string(),
            album_id: AlbumId::new("al1"),
            album_title: "An Album".to_string(),
            track_number: 1,
            disc_number: 1,
            duration: TrackDuration::from_secs(200),
            quality: Quality::Lossless,
            explicit: false,
            ai: false,
            cover: None,
        }
    }

    #[test]
    fn nothing_playing_shows_just_the_app_name() {
        assert_eq!(window_title(None), "Dunlin");
    }

    #[test]
    fn a_loaded_track_shows_artist_dash_title() {
        let track = track("Nova Fenwick", "Low Tide");
        assert_eq!(window_title(Some(&track)), "Nova Fenwick - Low Tide");
    }
}
