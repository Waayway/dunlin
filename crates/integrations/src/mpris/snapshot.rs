use app_core::{PlaybackStatus, PlayerState, RepeatMode, ShuffleMode, TrackDuration};

use crate::art::ArtUrlSource;
use crate::mpris::track_path::{NO_TRACK_PATH, track_path};

/// Everything an MPRIS client can read about the player, as plain data.
///
/// This is the whole D-Bus-facing state in one value, so that mapping from `PlayerState`
/// stays a pure function and the diff between two updates is a pure function too.
#[derive(Debug, Clone, PartialEq)]
pub struct MprisSnapshot {
    pub status: PlaybackStatus,
    /// The `mpris:trackid` object path; `NO_TRACK_PATH` when nothing is loaded.
    pub track_path: String,
    pub title: Option<String>,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub track_number: Option<i32>,
    pub length: Option<TrackDuration>,
    pub art_url: Option<String>,
    pub position: TrackDuration,
    pub volume: f64,
    /// The spec's `Rate`: how fast playback runs, 1.0 being normal. Carried in the
    /// snapshot (unlike `LoopStatus`/`Shuffle`, which are not) because clients extrapolate
    /// the position between `Seeked` signals from it — a widget that did not know about a
    /// 2x would show a progress bar running at half the real pace.
    pub rate: f64,
    /// Whether the context queue is in some shuffled order — MPRIS's `Shuffle`, carried
    /// (unlike before) so a widget's toggle reflects what the player is actually doing.
    pub shuffle: ShuffleMode,
    /// MPRIS's `LoopStatus`, in the player's own terms.
    pub repeat: RepeatMode,
    pub can_go_next: bool,
    pub can_go_previous: bool,
    pub can_play: bool,
    pub can_pause: bool,
    pub can_seek: bool,
}

impl Default for MprisSnapshot {
    fn default() -> Self {
        Self {
            status: PlaybackStatus::Stopped,
            track_path: NO_TRACK_PATH.to_string(),
            title: None,
            artists: Vec::new(),
            album: None,
            track_number: None,
            length: None,
            art_url: None,
            position: TrackDuration::ZERO,
            volume: 1.0,
            rate: 1.0,
            shuffle: ShuffleMode::Off,
            repeat: RepeatMode::Off,
            can_go_next: false,
            can_go_previous: false,
            can_play: false,
            can_pause: false,
            can_seek: false,
        }
    }
}

impl MprisSnapshot {
    /// Maps a player snapshot to what MPRIS clients should see. With no current track the
    /// status is `Stopped` and every `Can*` is false, which is what the spec asks for.
    pub fn from_state(state: &PlayerState, art: &dyn ArtUrlSource) -> Self {
        // The spec's `Volume` is the linear multiplier, which is what `PlayerState`
        // holds — the slider's dB position never leaves the UI (`app_core::volume`).
        let volume = f64::from(state.volume.clamp(0.0, 1.0));
        // Already on the engine's 0.5..=2.0 grid, so nothing to clamp: `PlaybackSpeed` is
        // the only way a speed reaches the player at all.
        let rate = state.speed.as_f64();
        // Shuffle/repeat are a transport-wide setting, not a property of the current
        // track, so they are carried even with nothing loaded — the same reasoning as
        // `rate` above.
        let shuffle = state.shuffle;
        let repeat = state.repeat;
        let Some(track) = state.current_track() else {
            return Self {
                volume,
                rate,
                shuffle,
                repeat,
                ..Self::default()
            };
        };
        let index = state.queue_index.unwrap_or(0);
        Self {
            status: state.status,
            track_path: track_path(&track.id),
            title: Some(track.title.clone()),
            artists: vec![track.artist_name.clone()],
            album: Some(track.album_title.clone()),
            track_number: i32::try_from(track.track_number).ok(),
            length: Some(track.duration),
            art_url: art.art_url(track),
            position: state.position,
            volume,
            rate,
            shuffle,
            repeat,
            can_go_next: index + 1 < state.queue.len(),
            can_go_previous: index > 0,
            can_play: true,
            can_pause: true,
            can_seek: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::{NoArtUrls, TidalCoverArt};
    use app_core::Track;

    fn state_with(tracks: Vec<Track>, index: Option<usize>) -> PlayerState {
        PlayerState {
            queue: tracks,
            queue_index: index,
            ..PlayerState::default()
        }
    }

    #[test]
    fn an_empty_queue_maps_to_stopped_with_no_metadata() {
        let snapshot = MprisSnapshot::from_state(&PlayerState::default(), &NoArtUrls);
        assert_eq!(snapshot.status, PlaybackStatus::Stopped);
        assert_eq!(snapshot.track_path, NO_TRACK_PATH);
        assert_eq!(snapshot.title, None);
        assert!(snapshot.artists.is_empty());
        assert_eq!(snapshot.length, None);
        assert!(!snapshot.can_play);
        assert!(!snapshot.can_seek);
    }

    #[test]
    fn a_loaded_track_maps_title_artist_album_and_length() {
        let tracks = app_fakes::build_tracks();
        let track = tracks[0].clone();
        let state = state_with(tracks, Some(0));

        let snapshot = MprisSnapshot::from_state(&state, &NoArtUrls);
        assert_eq!(snapshot.title.as_deref(), Some(track.title.as_str()));
        assert_eq!(snapshot.artists, vec![track.artist_name.clone()]);
        assert_eq!(snapshot.album.as_deref(), Some(track.album_title.as_str()));
        assert_eq!(snapshot.length, Some(track.duration));
        assert_eq!(snapshot.track_path, track_path(&track.id));
    }

    #[test]
    fn a_queue_in_the_middle_can_go_both_ways() {
        let state = state_with(app_fakes::build_tracks(), Some(2));
        let snapshot = MprisSnapshot::from_state(&state, &NoArtUrls);
        assert!(snapshot.can_go_next);
        assert!(snapshot.can_go_previous);
    }

    #[test]
    fn the_first_track_cannot_go_previous_and_the_last_cannot_go_next() {
        let tracks = app_fakes::build_tracks();
        let last = tracks.len() - 1;

        let first = MprisSnapshot::from_state(&state_with(tracks.clone(), Some(0)), &NoArtUrls);
        assert!(first.can_go_next);
        assert!(!first.can_go_previous);

        let end = MprisSnapshot::from_state(&state_with(tracks, Some(last)), &NoArtUrls);
        assert!(!end.can_go_next);
        assert!(end.can_go_previous);
    }

    #[test]
    fn status_position_and_volume_come_straight_from_the_player() {
        let mut state = state_with(app_fakes::build_tracks(), Some(0));
        state.status = PlaybackStatus::Playing;
        state.position = TrackDuration::from_secs(42);
        state.volume = 0.25;

        let snapshot = MprisSnapshot::from_state(&state, &NoArtUrls);
        assert_eq!(snapshot.status, PlaybackStatus::Playing);
        assert_eq!(snapshot.position, TrackDuration::from_secs(42));
        assert_eq!(snapshot.volume, 0.25);
    }

    /// Shuffle and repeat round-trip through the snapshot, with or without a track
    /// loaded — both are a transport setting, not a property of the current track.
    #[test]
    fn shuffle_and_repeat_follow_the_player_with_or_without_a_track() {
        let mut state = state_with(app_fakes::build_tracks(), Some(0));
        state.shuffle = app_core::ShuffleMode::Tracks;
        state.repeat = app_core::RepeatMode::All;
        let snapshot = MprisSnapshot::from_state(&state, &NoArtUrls);
        assert_eq!(snapshot.shuffle, app_core::ShuffleMode::Tracks);
        assert_eq!(snapshot.repeat, app_core::RepeatMode::All);

        let empty = PlayerState {
            shuffle: app_core::ShuffleMode::ArtistRuns,
            repeat: app_core::RepeatMode::One,
            ..PlayerState::default()
        };
        let snapshot = MprisSnapshot::from_state(&empty, &NoArtUrls);
        assert_eq!(snapshot.shuffle, app_core::ShuffleMode::ArtistRuns);
        assert_eq!(snapshot.repeat, app_core::RepeatMode::One);
    }

    /// `Rate` follows the player's speed, with or without a track loaded — a client that
    /// read it while the queue was empty would otherwise be told 1.0 and then never see a
    /// change when playback started.
    #[test]
    fn the_rate_follows_the_players_speed() {
        let mut state = state_with(app_fakes::build_tracks(), Some(0));
        assert_eq!(MprisSnapshot::from_state(&state, &NoArtUrls).rate, 1.0);

        state.speed = app_core::PlaybackSpeed::MAX;
        assert_eq!(MprisSnapshot::from_state(&state, &NoArtUrls).rate, 2.0);

        let empty = PlayerState {
            speed: app_core::PlaybackSpeed::MIN,
            ..PlayerState::default()
        };
        assert_eq!(MprisSnapshot::from_state(&empty, &NoArtUrls).rate, 0.5);
    }

    #[test]
    fn a_volume_outside_the_unit_range_is_clamped() {
        let mut state = state_with(app_fakes::build_tracks(), Some(0));
        state.volume = 4.0;
        assert_eq!(MprisSnapshot::from_state(&state, &NoArtUrls).volume, 1.0);
        state.volume = -1.0;
        assert_eq!(MprisSnapshot::from_state(&state, &NoArtUrls).volume, 0.0);
    }

    #[test]
    fn art_url_comes_from_the_injected_source() {
        let state = state_with(app_fakes::build_tracks(), Some(0));
        assert_eq!(MprisSnapshot::from_state(&state, &NoArtUrls).art_url, None);

        let snapshot = MprisSnapshot::from_state(&state, &TidalCoverArt::default());
        let expected = state.current_track().and_then(|track| {
            track
                .cover
                .as_ref()
                .map(|cover| cover.url(app_core::ImageSize::W640, app_core::ImageKind::Standard))
        });
        assert_eq!(snapshot.art_url, expected);
    }

    #[test]
    fn an_index_past_the_end_of_the_queue_is_treated_as_no_track() {
        let state = state_with(app_fakes::build_tracks(), Some(999));
        let snapshot = MprisSnapshot::from_state(&state, &NoArtUrls);
        assert_eq!(snapshot.status, PlaybackStatus::Stopped);
        assert_eq!(snapshot.track_path, NO_TRACK_PATH);
    }
}
