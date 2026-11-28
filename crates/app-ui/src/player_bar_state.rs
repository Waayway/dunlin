use app_core::{PlaybackStatus, PlayerState, TrackDuration};

/// What the player bar shows, derived from a `PlayerState` snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerBarViewModel {
    pub has_track: bool,
    pub title: String,
    pub artist: String,
    pub is_playing: bool,
    pub position_label: String,
    pub duration_label: String,
    pub progress_fraction: f32,
    pub volume_percent: u8,
    pub quality_label: String,
    pub buffering: bool,
    pub error: Option<String>,
}

pub fn view_model(state: &PlayerState) -> PlayerBarViewModel {
    let volume_percent = (state.volume * 100.0).round() as u8;
    let quality_label = quality_label(state);
    let common = (state.buffering, state.error.clone());
    match state.current_track() {
        Some(track) => {
            let total = track.duration.as_secs().max(1);
            let position = state.position.as_secs().min(total);
            PlayerBarViewModel {
                has_track: true,
                title: track.title.clone(),
                artist: track.artist_name.clone(),
                is_playing: state.status == PlaybackStatus::Playing,
                position_label: state.position.to_string(),
                duration_label: track.duration.to_string(),
                progress_fraction: position as f32 / total as f32,
                volume_percent,
                quality_label,
                buffering: common.0,
                error: common.1,
            }
        }
        None => PlayerBarViewModel {
            has_track: false,
            title: "Nothing playing".to_string(),
            artist: String::new(),
            is_playing: false,
            position_label: TrackDuration::ZERO.to_string(),
            duration_label: TrackDuration::ZERO.to_string(),
            progress_fraction: 0.0,
            volume_percent,
            quality_label,
            buffering: common.0,
            error: common.1,
        },
    }
}

/// The real, currently-decoding format (`state.stream`) when known — e.g. "FLAC
/// 16/44.1" — falling back to the queued track's catalog-nominal quality while still
/// buffering, or to `state.quality` with nothing queued at all.
fn quality_label(state: &PlayerState) -> String {
    if let Some(stream) = &state.stream {
        match (stream.bit_depth, stream.sample_rate) {
            (Some(bit_depth), Some(sample_rate)) => format!(
                "{} {}/{:.1}",
                stream.quality.badge_label(),
                bit_depth,
                sample_rate as f32 / 1000.0
            ),
            (None, Some(sample_rate)) => format!(
                "{} {:.1}kHz",
                stream.quality.badge_label(),
                sample_rate as f32 / 1000.0
            ),
            _ => stream.quality.badge_label().to_string(),
        }
    } else if let Some(track) = state.current_track() {
        track.quality.badge_label().to_string()
    } else {
        state.quality.badge_label().to_string()
    }
}

/// A user-facing intent on the player bar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlayerBarAction {
    TogglePlayPause,
    Next,
    Previous,
    SetVolume(f32),
}

/// What transport call that intent should trigger.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlayerIntent {
    Play,
    Pause,
    Next,
    Previous,
    SetVolume(f32),
}

/// Pure player-state reducer: current status + a UI action -> the transport intent to carry
/// out. Only `TogglePlayPause` actually depends on the current state (everything else is a
/// 1:1 mapping), which is exactly the bit worth covering without a real player or gpui.
pub fn reduce(status: PlaybackStatus, action: PlayerBarAction) -> PlayerIntent {
    match action {
        PlayerBarAction::TogglePlayPause => {
            if status == PlaybackStatus::Playing {
                PlayerIntent::Pause
            } else {
                PlayerIntent::Play
            }
        }
        PlayerBarAction::Next => PlayerIntent::Next,
        PlayerBarAction::Previous => PlayerIntent::Previous,
        PlayerBarAction::SetVolume(volume) => PlayerIntent::SetVolume(volume),
    }
}

#[cfg(test)]
mod tests {
    use app_core::{ArtistId, Quality, Track, TrackId};

    use super::*;

    fn track() -> Track {
        Track {
            id: TrackId::new("t1"),
            title: "Static Bloom".to_string(),
            artist_id: ArtistId::new("a1"),
            artist_name: "Nova Fenwick".to_string(),
            album_id: app_core::AlbumId::new("al1"),
            album_title: "Amber Static".to_string(),
            track_number: 1,
            duration: TrackDuration::from_secs(200),
            quality: Quality::Lossless,
            explicit: false,
            cover: None,
        }
    }

    #[test]
    fn empty_queue_shows_nothing_playing() {
        let state = PlayerState::default();
        let vm = view_model(&state);
        assert!(!vm.has_track);
        assert_eq!(vm.title, "Nothing playing");
        assert_eq!(vm.progress_fraction, 0.0);
    }

    #[test]
    fn current_track_drives_title_artist_and_progress() {
        let state = PlayerState {
            queue: vec![track()],
            queue_index: Some(0),
            position: TrackDuration::from_secs(100),
            status: PlaybackStatus::Playing,
            ..Default::default()
        };

        let vm = view_model(&state);
        assert!(vm.has_track);
        assert!(vm.is_playing);
        assert_eq!(vm.title, "Static Bloom");
        assert_eq!(vm.artist, "Nova Fenwick");
        assert_eq!(vm.quality_label, "FLAC");
        assert!((vm.progress_fraction - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn the_real_decoded_stream_overrides_the_catalogs_nominal_quality() {
        let state = PlayerState {
            queue: vec![track()],
            queue_index: Some(0),
            stream: Some(app_core::StreamInfo {
                quality: Quality::HiRes,
                codec: "flac".to_string(),
                sample_rate: Some(44_100),
                bit_depth: Some(16),
            }),
            ..Default::default()
        };
        // The track's own nominal `Quality::Lossless` ("FLAC") is not what should show:
        // the real decoded format (`HI-RES 16/44.1`) takes priority.
        assert_eq!(view_model(&state).quality_label, "HI-RES 16/44.1");
    }

    #[test]
    fn buffering_and_error_pass_through_from_the_player_state() {
        let state = PlayerState {
            queue: vec![track()],
            queue_index: Some(0),
            buffering: true,
            error: Some("network error: timed out".to_string()),
            ..Default::default()
        };
        let vm = view_model(&state);
        assert!(vm.buffering);
        assert_eq!(vm.error, Some("network error: timed out".to_string()));
    }

    #[test]
    fn volume_is_reported_as_a_rounded_percentage() {
        let state = PlayerState {
            volume: 0.756,
            ..Default::default()
        };
        assert_eq!(view_model(&state).volume_percent, 76);
    }

    #[test]
    fn toggle_play_pause_depends_on_current_status() {
        assert_eq!(
            reduce(PlaybackStatus::Stopped, PlayerBarAction::TogglePlayPause),
            PlayerIntent::Play
        );
        assert_eq!(
            reduce(PlaybackStatus::Paused, PlayerBarAction::TogglePlayPause),
            PlayerIntent::Play
        );
        assert_eq!(
            reduce(PlaybackStatus::Playing, PlayerBarAction::TogglePlayPause),
            PlayerIntent::Pause
        );
    }

    #[test]
    fn other_actions_map_one_to_one_regardless_of_status() {
        for status in [
            PlaybackStatus::Stopped,
            PlaybackStatus::Playing,
            PlaybackStatus::Paused,
        ] {
            assert_eq!(reduce(status, PlayerBarAction::Next), PlayerIntent::Next);
            assert_eq!(
                reduce(status, PlayerBarAction::Previous),
                PlayerIntent::Previous
            );
            assert_eq!(
                reduce(status, PlayerBarAction::SetVolume(0.4)),
                PlayerIntent::SetVolume(0.4)
            );
        }
    }
}
