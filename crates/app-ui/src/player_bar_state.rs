use app_core::volume::{gain_to_position, nudge_position, position_to_gain};
use app_core::{
    AlbumId, ArtistId, ImageId, PlaybackSpeed, PlaybackStatus, PlayerState, RepeatMode,
    ShuffleMode, TrackDuration, TrackId, volume_label,
};

use gpui::assets::IconName;

/// What the player bar shows, derived from a `PlayerState` snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerBarViewModel {
    pub has_track: bool,
    /// For the favorite-heart button — reuses `AppShell::favorite_track_button`, which
    /// needs the id to look up and toggle the favorite state.
    pub track_id: Option<TrackId>,
    pub title: String,
    /// TIDAL's "wholly AI-generated" label on the current track.
    pub ai: bool,
    pub artist: String,
    pub artist_id: Option<ArtistId>,
    pub album_id: Option<AlbumId>,
    pub album_title: String,
    /// The playing track's cover, for the same `Cover` component every other page uses
    /// — `None` shows the gradient placeholder, same as a track with no cover anywhere
    /// else in the app.
    pub cover: Option<ImageId>,
    pub is_playing: bool,
    pub position_label: String,
    pub duration_label: String,
    pub progress_fraction: f32,
    /// Where the volume slider sits, `0.0..=1.0` — converted from the player's linear
    /// `PlayerState::volume` gain by `app_core::volume::gain_to_position`. The slider
    /// and the persisted setting speak this; nothing below the UI does.
    pub volume_position: f32,
    /// The always-visible readout next to the slider: `Mute`, `-18 dB`, `0 dB`.
    pub volume_label: String,
    pub quality_label: String,
    pub buffering: bool,
    pub error: Option<String>,
    pub shuffle: ShuffleMode,
    pub repeat: RepeatMode,
    /// How many tracks are still to play — the user queue plus the rest of the
    /// context — for the queue button's count.
    pub queue_length: usize,
}

impl PlayerBarViewModel {
    /// `repeat-1` (a baked-in "1" glyph) once the mode is `RepeatMode::One`; the plain
    /// cycle icon for `Off`/`All`, which differ only by the icon's accent colour.
    pub fn repeat_icon(&self) -> IconName {
        match self.repeat {
            RepeatMode::One => IconName::Repeat1,
            RepeatMode::Off | RepeatMode::All => IconName::Repeat,
        }
    }

    /// One icon per shuffle mode, so the button says *which* shuffle is on and not only
    /// that one is: the crossing arrows for a track shuffle (and for off, where the
    /// muted colour carries the state), a disc for album runs, a pair of people for
    /// artist runs. Same idea as `repeat_icon`'s `repeat-1`.
    pub fn shuffle_icon(&self) -> IconName {
        match self.shuffle {
            ShuffleMode::Off | ShuffleMode::Tracks => IconName::Shuffle,
            ShuffleMode::AlbumRuns => IconName::DiscAlbum,
            ShuffleMode::ArtistRuns => IconName::Users,
        }
    }

    /// Mute, then three audible tiers by Lucide's own convention: no sound-wave arcs,
    /// one, two — by thirds of the **slider position** (`<0.34`, `<0.67`), so the icon
    /// matches where the handle is rather than the gain, which spends most of its range
    /// in the bottom fifth of the slider.
    pub fn volume_icon(&self) -> IconName {
        match self.volume_position {
            position if position <= 0.0 => IconName::VolumeX,
            position if position < 0.34 => IconName::Volume,
            position if position < 0.67 => IconName::Volume1,
            _ => IconName::Volume2,
        }
    }

    pub fn is_muted(&self) -> bool {
        self.volume_position <= 0.0
    }
}

pub fn view_model(state: &PlayerState) -> PlayerBarViewModel {
    // `state.volume` is the engine's linear gain; the slider and the readout are the one
    // place that turns it back into a position on the dB curve.
    let volume_position = gain_to_position(state.volume);
    let volume = (volume_position, volume_label(volume_position));
    let quality_label = quality_label(state);
    let common = (state.buffering, state.error.clone());
    let modes = (state.shuffle, state.repeat, state.remaining_count());
    match state.current_track() {
        Some(track) => {
            let total = track.duration.as_secs().max(1);
            let position = state.position.as_secs().min(total);
            PlayerBarViewModel {
                has_track: true,
                track_id: Some(track.id.clone()),
                title: track.title.clone(),
                ai: track.ai,
                artist: track.artist_name.clone(),
                artist_id: Some(track.artist_id.clone()),
                album_id: Some(track.album_id.clone()),
                album_title: track.album_title.clone(),
                cover: track.cover.clone(),
                is_playing: state.status == PlaybackStatus::Playing,
                position_label: state.position.to_string(),
                duration_label: track.duration.to_string(),
                progress_fraction: position as f32 / total as f32,
                volume_position: volume.0,
                volume_label: volume.1,
                quality_label,
                buffering: common.0,
                error: common.1,
                shuffle: modes.0,
                repeat: modes.1,
                queue_length: modes.2,
            }
        }
        None => PlayerBarViewModel {
            has_track: false,
            track_id: None,
            title: "Nothing playing".to_string(),
            ai: false,
            artist: String::new(),
            artist_id: None,
            album_id: None,
            album_title: String::new(),
            cover: None,
            is_playing: false,
            position_label: TrackDuration::ZERO.to_string(),
            duration_label: TrackDuration::ZERO.to_string(),
            progress_fraction: 0.0,
            volume_position: volume.0,
            volume_label: volume.1,
            quality_label,
            buffering: common.0,
            error: common.1,
            shuffle: modes.0,
            repeat: modes.1,
            queue_length: modes.2,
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
    /// A new **slider position** (`0.0..=1.0`), straight from the slider's click/drag.
    SetVolume(f32),
    /// The slider's Up/Down arrows (and Shift+arrow): move the position by this much.
    NudgeVolume(f32),
    /// One press of the single shuffle button, cycling off -> shuffle -> album runs ->
    /// artist runs -> off.
    CycleShuffle,
    /// Exactly this mode, from a menu row that names it (the command palette's
    /// "Shuffle: Album runs") rather than from the cycling button.
    SetShuffle(ShuffleMode),
    /// A new order for the tracks still to come, without restarting the one playing.
    Reshuffle,
    /// One press of the single repeat button, cycling off -> all -> one -> off.
    CycleRepeat,
    /// Exactly this mode, same reason as [`PlayerBarAction::SetShuffle`].
    SetRepeat(RepeatMode),
    /// A relative seek, in seconds — the Left/Right arrow shortcuts.
    SeekBy(i64),
    /// A row of the speed menu (`components/speed_menu.rs`): play at this speed.
    SetSpeed(PlaybackSpeed),
}

/// What transport call that intent should trigger.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlayerIntent {
    Play,
    Pause,
    Next,
    Previous,
    /// A **linear gain** (`0.0..=1.0`), already off the dB curve — `Player::set_volume`
    /// takes nothing else. This is the one place the conversion happens.
    SetVolume(f32),
    SetShuffle(ShuffleMode),
    Reshuffle,
    SetRepeat(RepeatMode),
    /// Already resolved to an absolute position, clamped into the current track.
    Seek(TrackDuration),
    SetSpeed(PlaybackSpeed),
}

/// Pure player-state reducer: the current state + a UI action -> the transport intent to
/// carry out. Everything that depends on where the player already is lives here:
/// play/pause, the shuffle toggle, the repeat cycle, a relative seek's clamping — and the
/// volume curve, since a nudge is relative to the position the player is already at.
pub fn reduce(state: &PlayerState, action: PlayerBarAction) -> PlayerIntent {
    match action {
        PlayerBarAction::TogglePlayPause => {
            if state.status == PlaybackStatus::Playing {
                PlayerIntent::Pause
            } else {
                PlayerIntent::Play
            }
        }
        PlayerBarAction::Next => PlayerIntent::Next,
        PlayerBarAction::Previous => PlayerIntent::Previous,
        PlayerBarAction::SetVolume(position) => PlayerIntent::SetVolume(position_to_gain(position)),
        PlayerBarAction::NudgeVolume(delta) => PlayerIntent::SetVolume(position_to_gain(
            nudge_position(gain_to_position(state.volume), delta),
        )),
        PlayerBarAction::CycleShuffle => PlayerIntent::SetShuffle(state.shuffle.next()),
        // A row that names its mode has nothing to reduce against, the same as a speed
        // row below: what it says is what it sets.
        PlayerBarAction::SetShuffle(mode) => PlayerIntent::SetShuffle(mode),
        PlayerBarAction::Reshuffle => PlayerIntent::Reshuffle,
        PlayerBarAction::CycleRepeat => PlayerIntent::SetRepeat(state.repeat.next()),
        PlayerBarAction::SetRepeat(mode) => PlayerIntent::SetRepeat(mode),
        PlayerBarAction::SeekBy(offset) => PlayerIntent::Seek(seek_target(state, offset)),
        // The menu row already carries a `PlaybackSpeed`, which cannot be out of range or
        // off the 0.05 grid — there is nothing about the current state to reduce against.
        PlayerBarAction::SetSpeed(speed) => PlayerIntent::SetSpeed(speed),
    }
}

/// `offset` seconds from the current position, never before the start and never past
/// the current track's end (seeking past the end would just drop the rest of it).
fn seek_target(state: &PlayerState, offset: i64) -> TrackDuration {
    let position = state.position.as_secs() as i64;
    let limit = state
        .current_track()
        .map_or(0, |track| track.duration.as_secs());
    let target = position.saturating_add(offset).max(0) as u64;
    TrackDuration::from_secs(target.min(limit))
}

#[cfg(test)]
mod tests {
    use app_core::{ArtistId, Quality, Track, TrackId};

    use super::*;

    fn track() -> Track {
        Track {
            meta: Default::default(),
            id: TrackId::new("t1"),
            title: "Static Bloom".to_string(),
            artist_id: ArtistId::new("a1"),
            artist_name: "Nova Fenwick".to_string(),
            album_id: app_core::AlbumId::new("al1"),
            album_title: "Amber Static".to_string(),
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
        assert_eq!(vm.track_id, Some(TrackId::new("t1")));
        assert_eq!(vm.title, "Static Bloom");
        assert_eq!(vm.artist, "Nova Fenwick");
        assert_eq!(vm.artist_id, Some(ArtistId::new("a1")));
        assert_eq!(vm.album_id, Some(app_core::AlbumId::new("al1")));
        assert_eq!(vm.album_title, "Amber Static");
        assert_eq!(vm.quality_label, "FLAC");
        assert!((vm.progress_fraction - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn nothing_playing_has_no_album_or_artist_link_target() {
        let vm = view_model(&PlayerState::default());
        assert_eq!(vm.artist_id, None);
        assert_eq!(vm.album_id, None);
    }

    #[test]
    fn the_current_track_s_ai_flag_reaches_the_view_model() {
        let mut ai_track = track();
        ai_track.ai = true;
        let state = PlayerState {
            queue: vec![ai_track],
            queue_index: Some(0),
            ..Default::default()
        };
        assert!(view_model(&state).ai);
        assert!(!view_model(&PlayerState::default()).ai);
    }

    #[test]
    fn duration_label_shows_the_track_total_not_time_remaining() {
        let state = PlayerState {
            queue: vec![track()],
            queue_index: Some(0),
            position: TrackDuration::from_secs(150),
            ..Default::default()
        };
        // Elapsed (left) moves with position; total (right) stays the track's full
        // length throughout, never counting down — a deliberate choice (see
        // docs/research/player-bar.md), not an oversight.
        assert_eq!(view_model(&state).position_label, "2:30");
        assert_eq!(view_model(&state).duration_label, "3:20");
    }

    #[test]
    fn the_repeat_icon_is_the_one_badge_only_in_repeat_one() {
        let mut state = PlayerState::default();
        for (mode, expected) in [
            (RepeatMode::Off, IconName::Repeat),
            (RepeatMode::All, IconName::Repeat),
            (RepeatMode::One, IconName::Repeat1),
        ] {
            state.repeat = mode;
            assert_eq!(view_model(&state).repeat_icon(), expected);
        }
    }

    #[test]
    fn the_volume_icon_follows_the_slider_position_in_thirds_with_zero_as_a_distinct_mute() {
        let cases = [
            (0.0, IconName::VolumeX),
            (0.1, IconName::Volume),
            (0.33, IconName::Volume),
            (0.34, IconName::Volume1),
            (0.66, IconName::Volume1),
            (0.67, IconName::Volume2),
            (1.0, IconName::Volume2),
        ];
        for (position, expected) in cases {
            // The player holds a gain, so the thresholds are only in thirds of the
            // slider once `view_model` has converted it back.
            let state = PlayerState {
                volume: position_to_gain(position),
                ..PlayerState::default()
            };
            let vm = view_model(&state);
            assert_eq!(
                vm.volume_icon(),
                expected,
                "position {position} should pick {expected:?}"
            );
            assert_eq!(vm.is_muted(), position == 0.0);
        }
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
    fn the_players_gain_is_reported_as_a_slider_position_and_a_db_readout() {
        let state = PlayerState {
            volume: position_to_gain(0.7),
            ..Default::default()
        };
        let vm = view_model(&state);
        assert!((vm.volume_position - 0.7).abs() < 1e-4);
        assert_eq!(vm.volume_label, "-18 dB");

        // A gain that did not come from our own slider (an MPRIS client setting
        // `Volume = 0.5`, which is linear by spec) still reads back sensibly.
        let mpris = PlayerState {
            volume: 0.5,
            ..Default::default()
        };
        let vm = view_model(&mpris);
        assert!((vm.volume_position - 0.8996).abs() < 1e-3);
        assert_eq!(vm.volume_label, "-6 dB");

        let silent = PlayerState {
            volume: 0.0,
            ..Default::default()
        };
        assert_eq!(view_model(&silent).volume_label, "Mute");
        assert_eq!(view_model(&silent).volume_position, 0.0);
    }

    #[test]
    fn a_slider_position_becomes_the_gain_the_player_takes() {
        let state = PlayerState::default();
        for (position, gain) in [(0.0, 0.0), (0.5, 0.031_622_776), (1.0, 1.0)] {
            let PlayerIntent::SetVolume(sent) =
                reduce(&state, PlayerBarAction::SetVolume(position))
            else {
                panic!("a volume action must produce a volume intent");
            };
            assert!(
                (sent - gain).abs() < 1e-6,
                "position {position} should send gain {gain}, sent {sent}"
            );
        }
    }

    #[test]
    fn a_nudge_moves_the_position_not_the_gain() {
        let state = PlayerState {
            volume: position_to_gain(0.5),
            ..PlayerState::default()
        };
        let PlayerIntent::SetVolume(sent) = reduce(&state, PlayerBarAction::NudgeVolume(0.02))
        else {
            panic!("a nudge must produce a volume intent");
        };
        // 0.5 -> 0.52, i.e. -30 dB -> -28.8 dB, not "gain + 0.02".
        assert!((gain_to_position(sent) - 0.52).abs() < 1e-4);
        assert!((app_core::volume::gain_to_db(sent).unwrap() - -28.8).abs() < 1e-3);

        // Down from the bottom stays at silence; up from the top stays at unity.
        let silent = PlayerState {
            volume: 0.0,
            ..PlayerState::default()
        };
        assert_eq!(
            reduce(&silent, PlayerBarAction::NudgeVolume(-0.02)),
            PlayerIntent::SetVolume(0.0)
        );
        let full = PlayerState {
            volume: 1.0,
            ..PlayerState::default()
        };
        assert_eq!(
            reduce(&full, PlayerBarAction::NudgeVolume(0.05)),
            PlayerIntent::SetVolume(1.0)
        );
    }

    fn with_status(status: PlaybackStatus) -> PlayerState {
        PlayerState {
            status,
            ..PlayerState::default()
        }
    }

    #[test]
    fn toggle_play_pause_depends_on_current_status() {
        assert_eq!(
            reduce(
                &with_status(PlaybackStatus::Stopped),
                PlayerBarAction::TogglePlayPause
            ),
            PlayerIntent::Play
        );
        assert_eq!(
            reduce(
                &with_status(PlaybackStatus::Paused),
                PlayerBarAction::TogglePlayPause
            ),
            PlayerIntent::Play
        );
        assert_eq!(
            reduce(
                &with_status(PlaybackStatus::Playing),
                PlayerBarAction::TogglePlayPause
            ),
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
            let state = with_status(status);
            assert_eq!(reduce(&state, PlayerBarAction::Next), PlayerIntent::Next);
            assert_eq!(
                reduce(&state, PlayerBarAction::Previous),
                PlayerIntent::Previous
            );
            assert_eq!(
                reduce(&state, PlayerBarAction::SetVolume(1.0)),
                PlayerIntent::SetVolume(1.0)
            );
        }
    }

    #[test]
    fn the_shuffle_button_cycles_off_tracks_album_runs_artist_runs_off() {
        let mut mode = ShuffleMode::Off;
        let mut seen = Vec::new();
        for _ in 0..4 {
            let state = PlayerState {
                shuffle: mode,
                ..PlayerState::default()
            };
            let PlayerIntent::SetShuffle(next) = reduce(&state, PlayerBarAction::CycleShuffle)
            else {
                panic!("the shuffle button must produce a shuffle intent");
            };
            seen.push(next);
            mode = next;
        }
        assert_eq!(
            seen,
            vec![
                ShuffleMode::Tracks,
                ShuffleMode::AlbumRuns,
                ShuffleMode::ArtistRuns,
                ShuffleMode::Off,
            ]
        );
    }

    #[test]
    fn a_reshuffle_does_not_depend_on_the_state_it_is_asked_from() {
        for mode in [
            ShuffleMode::Off,
            ShuffleMode::Tracks,
            ShuffleMode::AlbumRuns,
        ] {
            let state = PlayerState {
                shuffle: mode,
                ..PlayerState::default()
            };
            assert_eq!(
                reduce(&state, PlayerBarAction::Reshuffle),
                PlayerIntent::Reshuffle,
                "the player decides what a reshuffle means with shuffle {mode:?}"
            );
        }
    }

    #[test]
    fn each_shuffle_mode_has_its_own_button_icon_and_only_off_is_inactive() {
        let mut state = PlayerState::default();
        let mut icons = Vec::new();
        for mode in [
            ShuffleMode::Off,
            ShuffleMode::Tracks,
            ShuffleMode::AlbumRuns,
            ShuffleMode::ArtistRuns,
        ] {
            state.shuffle = mode;
            let vm = view_model(&state);
            assert_eq!(vm.shuffle, mode);
            assert_eq!(vm.shuffle.is_on(), mode != ShuffleMode::Off);
            icons.push(vm.shuffle_icon());
        }
        assert_eq!(
            icons,
            vec![
                IconName::Shuffle,
                IconName::Shuffle,
                IconName::DiscAlbum,
                IconName::Users,
            ],
            "off and a plain track shuffle share the icon and differ by colour; the run \
             modes get their own"
        );
    }

    #[test]
    fn the_repeat_button_cycles_off_all_one_off() {
        let mut mode = RepeatMode::Off;
        let mut seen = Vec::new();
        for _ in 0..3 {
            let state = PlayerState {
                repeat: mode,
                ..PlayerState::default()
            };
            let PlayerIntent::SetRepeat(next) = reduce(&state, PlayerBarAction::CycleRepeat) else {
                panic!("the repeat button must produce a repeat intent");
            };
            seen.push(next);
            mode = next;
        }
        assert_eq!(
            seen,
            vec![RepeatMode::All, RepeatMode::One, RepeatMode::Off]
        );
    }

    #[test]
    fn a_relative_seek_is_clamped_into_the_current_track() {
        let state = PlayerState {
            queue: vec![track()],
            queue_index: Some(0),
            position: TrackDuration::from_secs(100),
            ..PlayerState::default()
        };
        assert_eq!(
            reduce(&state, PlayerBarAction::SeekBy(5)),
            PlayerIntent::Seek(TrackDuration::from_secs(105))
        );
        assert_eq!(
            reduce(&state, PlayerBarAction::SeekBy(-5)),
            PlayerIntent::Seek(TrackDuration::from_secs(95))
        );

        let near_start = PlayerState {
            position: TrackDuration::from_secs(2),
            ..state.clone()
        };
        assert_eq!(
            reduce(&near_start, PlayerBarAction::SeekBy(-5)),
            PlayerIntent::Seek(TrackDuration::ZERO),
            "seeking back past the start must land on the start"
        );

        let near_end = PlayerState {
            position: TrackDuration::from_secs(198),
            ..state
        };
        assert_eq!(
            reduce(&near_end, PlayerBarAction::SeekBy(5)),
            PlayerIntent::Seek(TrackDuration::from_secs(200)),
            "seeking past the end must land on the end, not beyond it"
        );
    }

    /// A mode row names its mode, whatever mode the player is in: unlike the cycling
    /// button, picking "Album runs" twice lands on album runs both times.
    #[test]
    fn a_mode_row_sets_exactly_the_mode_it_names() {
        for from in ShuffleMode::ALL {
            let state = PlayerState {
                shuffle: from,
                ..PlayerState::default()
            };
            for to in ShuffleMode::ALL {
                assert_eq!(
                    reduce(&state, PlayerBarAction::SetShuffle(to)),
                    PlayerIntent::SetShuffle(to)
                );
            }
        }
        for from in RepeatMode::ALL {
            let state = PlayerState {
                repeat: from,
                ..PlayerState::default()
            };
            for to in RepeatMode::ALL {
                assert_eq!(
                    reduce(&state, PlayerBarAction::SetRepeat(to)),
                    PlayerIntent::SetRepeat(to)
                );
            }
        }
    }

    /// A speed row maps straight through, from whatever speed the player is already at —
    /// the menu's own `stepped` rows are what make a relative change, not the reducer.
    #[test]
    fn a_speed_row_sets_exactly_the_speed_it_names() {
        for from in [
            PlaybackSpeed::MIN,
            PlaybackSpeed::NORMAL,
            PlaybackSpeed::MAX,
        ] {
            let state = PlayerState {
                speed: from,
                ..PlayerState::default()
            };
            for to in PlaybackSpeed::PRESETS {
                assert_eq!(
                    reduce(&state, PlayerBarAction::SetSpeed(to)),
                    PlayerIntent::SetSpeed(to)
                );
            }
        }
    }

    #[test]
    fn a_relative_seek_with_nothing_playing_stays_at_zero() {
        assert_eq!(
            reduce(&PlayerState::default(), PlayerBarAction::SeekBy(5)),
            PlayerIntent::Seek(TrackDuration::ZERO)
        );
    }

    #[test]
    fn the_remaining_count_and_modes_reach_the_view_model() {
        let state = PlayerState {
            queue: vec![track(), track(), track()],
            queue_index: Some(0),
            user_queue: vec![track()],
            shuffle: ShuffleMode::Tracks,
            repeat: RepeatMode::One,
            ..PlayerState::default()
        };
        let vm = view_model(&state);
        assert_eq!(
            vm.queue_length, 3,
            "1 user-queue track plus 2 remaining context tracks"
        );
        assert_eq!(vm.shuffle, ShuffleMode::Tracks);
        assert_eq!(vm.repeat, RepeatMode::One);

        let empty = view_model(&PlayerState::default());
        assert_eq!(empty.queue_length, 0);
        assert_eq!(empty.shuffle, ShuffleMode::Off);
        assert_eq!(empty.repeat, RepeatMode::Off);
    }
}
