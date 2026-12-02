use app_core::{PlaybackStatus, TrackDuration};
use integrations::mpris::MprisSnapshot;

/// What the OS should show for the current track. Built from [`MprisSnapshot`] — the
/// same normalised view Linux's MPRIS handler already computes from `PlayerState` — so
/// there is one place that knows how to turn a track into "title, artist, album,
/// duration, art", not two.
#[derive(Debug, Clone, PartialEq)]
pub struct NowPlaying {
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration: Option<TrackDuration>,
    /// A URL the backend can load art from: a `file://` path for a cover this app
    /// already cached, or TIDAL's own resource URL otherwise. See `art_urls::CachedArtUrls`.
    pub cover_url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaybackReport {
    pub status: PlaybackStatus,
    pub position: TrackDuration,
}

/// `None` when nothing is loaded, which clears the OS's Now Playing display.
pub(crate) fn now_playing_from(snapshot: &MprisSnapshot) -> Option<NowPlaying> {
    Some(NowPlaying {
        title: snapshot.title.clone()?,
        artist: snapshot.artists.first().cloned(),
        album: snapshot.album.clone(),
        duration: snapshot.length,
        cover_url: snapshot.art_url.clone(),
    })
}

pub(crate) fn playback_from(snapshot: &MprisSnapshot) -> PlaybackReport {
    PlaybackReport {
        status: snapshot.status,
        position: snapshot.position,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::PlayerState;
    use integrations::NoArtUrls;

    #[test]
    fn an_empty_queue_has_no_now_playing_and_reports_stopped() {
        let snapshot = MprisSnapshot::from_state(&PlayerState::default(), &NoArtUrls);
        assert_eq!(now_playing_from(&snapshot), None);
        assert_eq!(playback_from(&snapshot).status, PlaybackStatus::Stopped);
    }

    #[test]
    fn a_loaded_track_carries_title_artist_album_and_duration() {
        let tracks = app_fakes::build_tracks();
        let track = tracks[0].clone();
        let state = PlayerState {
            queue: tracks,
            queue_index: Some(0),
            ..PlayerState::default()
        };
        let snapshot = MprisSnapshot::from_state(&state, &NoArtUrls);
        let now_playing = now_playing_from(&snapshot).expect("a track is loaded");
        assert_eq!(now_playing.title, track.title);
        assert_eq!(now_playing.artist, Some(track.artist_name));
        assert_eq!(now_playing.album, Some(track.album_title));
        assert_eq!(now_playing.duration, Some(track.duration));
    }
}
