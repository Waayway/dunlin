use app_core::{
    PlaybackSpeed, PlaybackStatus, PlayerState, RepeatMode, ShuffleMode, TrackDuration,
};

use crate::mpris::track_path::track_path;

const MICROS_PER_SEC: i64 = 1_000_000;

/// An incoming MPRIS method call or property set, in this crate's terms (so that planning
/// what it means needs no D-Bus types).
#[derive(Debug, Clone, PartialEq)]
pub enum MprisCommand {
    Play,
    Pause,
    PlayPause,
    Stop,
    Next,
    Previous,
    /// `Seek`: relative, in microseconds, may be negative.
    SeekBy(i64),
    /// `SetPosition`: absolute, in microseconds, for the track at `track_path`.
    SetPosition {
        track_path: String,
        micros: i64,
    },
    SetVolume(f64),
    /// `Rate`: playback speed, 1.0 being normal.
    SetRate(f64),
    /// `Shuffle`: the spec's two states, in the spec's own terms — `plan` picks which
    /// real `ShuffleMode` "on" means.
    SetShuffle(bool),
    /// `LoopStatus`, already translated into the player's own repeat mode (the mapping
    /// is 1:1 and lossless, so the interface does it on the way in, the same as it turns
    /// a `TrackId` into the plain `track_path` string `SetPosition` carries).
    SetLoopStatus(RepeatMode),
}

/// What a command should do to `app_core::Player`. Nothing else in this crate calls the
/// player, which keeps "what MPRIS asked for" testable without a player at all.
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerAction {
    Play,
    Pause,
    Next,
    Previous,
    Seek(TrackDuration),
    SetVolume(f32),
    SetSpeed(PlaybackSpeed),
    SetShuffle(ShuffleMode),
    SetRepeat(RepeatMode),
}

/// Translates a command against the current state into zero or more player calls.
///
/// Zero is a normal outcome: the spec asks a player to ignore what it cannot do (`Next` at
/// the end of the queue, `SetPosition` for a track that already changed) rather than to
/// raise an error.
pub fn plan(command: &MprisCommand, state: &PlayerState) -> Vec<PlayerAction> {
    let has_track = state.current_track().is_some();
    match command {
        MprisCommand::Play => {
            if has_track && state.status != PlaybackStatus::Playing {
                vec![PlayerAction::Play]
            } else {
                Vec::new()
            }
        }
        MprisCommand::Pause => {
            if state.status == PlaybackStatus::Playing {
                vec![PlayerAction::Pause]
            } else {
                Vec::new()
            }
        }
        MprisCommand::PlayPause => match state.status {
            PlaybackStatus::Playing => vec![PlayerAction::Pause],
            _ if has_track => vec![PlayerAction::Play],
            _ => Vec::new(),
        },
        MprisCommand::Stop => {
            if !has_track {
                return Vec::new();
            }
            // `app_core::Player` has no Stop: pause and rewind is the same observable
            // state, and a following Play restarts the track as the spec requires.
            let mut actions = Vec::new();
            if state.status == PlaybackStatus::Playing {
                actions.push(PlayerAction::Pause);
            }
            if state.position != TrackDuration::ZERO {
                actions.push(PlayerAction::Seek(TrackDuration::ZERO));
            }
            actions
        }
        MprisCommand::Next => {
            if can_go_next(state) {
                vec![PlayerAction::Next]
            } else {
                Vec::new()
            }
        }
        MprisCommand::Previous => {
            if can_go_previous(state) {
                vec![PlayerAction::Previous]
            } else {
                Vec::new()
            }
        }
        MprisCommand::SeekBy(offset) => plan_seek_by(*offset, state),
        MprisCommand::SetPosition {
            track_path: path,
            micros,
        } => plan_set_position(path, *micros, state),
        // MPRIS's `Volume` is a **linear** multiplier 0..1 by spec, and that is exactly
        // what `Player::set_volume` takes, so this stays a plain clamp: the dB curve
        // belongs to our own slider (`app_core::volume`) and converting here would
        // silently halve what every other MPRIS client asks for.
        MprisCommand::SetVolume(volume) => {
            vec![PlayerAction::SetVolume(volume.clamp(0.0, 1.0) as f32)]
        }
        // Rounded onto the 0.05 grid and clamped into 0.5..=2.0 by `PlaybackSpeed`, so a
        // client that ignores `MinimumRate`/`MaximumRate` (or sends a 0, which the spec
        // says to treat as a pause and which we take as the slowest speed instead of
        // dividing by it) gets the nearest speed the player can actually play at.
        MprisCommand::SetRate(rate) => {
            vec![PlayerAction::SetSpeed(PlaybackSpeed::from_f32(
                *rate as f32,
            ))]
        }
        // The spec's `Shuffle` is a bare on/off; `Tracks` is the mode a single press of
        // the player bar's own cycling button turns on, so that is what "on" means here.
        MprisCommand::SetShuffle(on) => {
            let mode = if *on {
                ShuffleMode::Tracks
            } else {
                ShuffleMode::Off
            };
            vec![PlayerAction::SetShuffle(mode)]
        }
        MprisCommand::SetLoopStatus(repeat) => vec![PlayerAction::SetRepeat(*repeat)],
    }
}

fn plan_seek_by(offset: i64, state: &PlayerState) -> Vec<PlayerAction> {
    let Some(track) = state.current_track() else {
        return Vec::new();
    };
    let current = seconds_to_micros(state.position);
    let length = seconds_to_micros(track.duration);
    let target = current.saturating_add(offset);
    if target >= length {
        // The spec: seeking past the end acts like Next.
        return if can_go_next(state) {
            vec![PlayerAction::Next]
        } else {
            Vec::new()
        };
    }
    vec![PlayerAction::Seek(micros_to_duration(target.max(0)))]
}

fn plan_set_position(path: &str, micros: i64, state: &PlayerState) -> Vec<PlayerAction> {
    let Some(track) = state.current_track() else {
        return Vec::new();
    };
    // A stale call (the track changed between the client reading Metadata and calling) is
    // ignored, as is a position outside the track.
    if path != track_path(&track.id) || micros < 0 || micros > seconds_to_micros(track.duration) {
        return Vec::new();
    }
    vec![PlayerAction::Seek(micros_to_duration(micros))]
}

fn can_go_next(state: &PlayerState) -> bool {
    match state.queue_index {
        Some(index) => index + 1 < state.queue.len(),
        None => false,
    }
}

fn can_go_previous(state: &PlayerState) -> bool {
    state.current_track().is_some() && state.queue_index.is_some_and(|index| index > 0)
}

fn seconds_to_micros(duration: TrackDuration) -> i64 {
    i64::try_from(duration.as_secs())
        .unwrap_or(i64::MAX / MICROS_PER_SEC)
        .saturating_mul(MICROS_PER_SEC)
}

fn micros_to_duration(micros: i64) -> TrackDuration {
    TrackDuration::from_secs(u64::try_from(micros / MICROS_PER_SEC).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::Track;

    fn tracks() -> Vec<Track> {
        app_fakes::build_tracks()
    }

    fn playing_at(index: usize, position: u64) -> PlayerState {
        PlayerState {
            queue: tracks(),
            queue_index: Some(index),
            status: PlaybackStatus::Playing,
            position: TrackDuration::from_secs(position),
            ..PlayerState::default()
        }
    }

    fn paused_at(index: usize, position: u64) -> PlayerState {
        PlayerState {
            status: PlaybackStatus::Paused,
            ..playing_at(index, position)
        }
    }

    #[test]
    fn play_while_paused_plays_and_while_playing_does_nothing() {
        assert_eq!(
            plan(&MprisCommand::Play, &paused_at(0, 0)),
            vec![PlayerAction::Play]
        );
        assert!(plan(&MprisCommand::Play, &playing_at(0, 0)).is_empty());
    }

    #[test]
    fn play_without_a_queue_does_nothing() {
        assert!(plan(&MprisCommand::Play, &PlayerState::default()).is_empty());
    }

    #[test]
    fn pause_only_acts_while_playing() {
        assert_eq!(
            plan(&MprisCommand::Pause, &playing_at(0, 0)),
            vec![PlayerAction::Pause]
        );
        assert!(plan(&MprisCommand::Pause, &paused_at(0, 0)).is_empty());
    }

    #[test]
    fn play_pause_toggles_both_ways() {
        assert_eq!(
            plan(&MprisCommand::PlayPause, &playing_at(0, 0)),
            vec![PlayerAction::Pause]
        );
        assert_eq!(
            plan(&MprisCommand::PlayPause, &paused_at(0, 0)),
            vec![PlayerAction::Play]
        );
        assert!(plan(&MprisCommand::PlayPause, &PlayerState::default()).is_empty());
    }

    #[test]
    fn stop_pauses_and_rewinds() {
        assert_eq!(
            plan(&MprisCommand::Stop, &playing_at(0, 30)),
            vec![PlayerAction::Pause, PlayerAction::Seek(TrackDuration::ZERO)]
        );
    }

    #[test]
    fn stop_on_an_already_stopped_player_does_nothing() {
        let state = PlayerState {
            status: PlaybackStatus::Stopped,
            ..playing_at(0, 0)
        };
        assert!(plan(&MprisCommand::Stop, &state).is_empty());
        assert!(plan(&MprisCommand::Stop, &PlayerState::default()).is_empty());
    }

    #[test]
    fn next_and_previous_respect_the_ends_of_the_queue() {
        let last = tracks().len() - 1;
        assert_eq!(
            plan(&MprisCommand::Next, &playing_at(0, 0)),
            vec![PlayerAction::Next]
        );
        assert!(plan(&MprisCommand::Next, &playing_at(last, 0)).is_empty());
        assert_eq!(
            plan(&MprisCommand::Previous, &playing_at(1, 0)),
            vec![PlayerAction::Previous]
        );
        assert!(plan(&MprisCommand::Previous, &playing_at(0, 0)).is_empty());
    }

    #[test]
    fn seek_forward_moves_by_the_offset() {
        assert_eq!(
            plan(&MprisCommand::SeekBy(10_000_000), &playing_at(0, 20)),
            vec![PlayerAction::Seek(TrackDuration::from_secs(30))]
        );
    }

    #[test]
    fn seek_backwards_past_the_start_clamps_to_zero() {
        assert_eq!(
            plan(&MprisCommand::SeekBy(-60_000_000), &playing_at(0, 5)),
            vec![PlayerAction::Seek(TrackDuration::ZERO)]
        );
    }

    #[test]
    fn seek_past_the_end_acts_like_next() {
        let state = playing_at(0, 10);
        assert_eq!(
            plan(&MprisCommand::SeekBy(3_600_000_000), &state),
            vec![PlayerAction::Next]
        );
    }

    #[test]
    fn seek_past_the_end_of_the_last_track_does_nothing() {
        let state = playing_at(tracks().len() - 1, 10);
        assert!(plan(&MprisCommand::SeekBy(3_600_000_000), &state).is_empty());
    }

    #[test]
    fn seek_without_a_track_does_nothing() {
        assert!(plan(&MprisCommand::SeekBy(1_000_000), &PlayerState::default()).is_empty());
    }

    #[test]
    fn set_position_seeks_to_an_absolute_position_on_the_current_track() {
        let state = playing_at(0, 10);
        let path = track_path(&state.current_track().unwrap().id);
        assert_eq!(
            plan(
                &MprisCommand::SetPosition {
                    track_path: path,
                    micros: 45_000_000,
                },
                &state
            ),
            vec![PlayerAction::Seek(TrackDuration::from_secs(45))]
        );
    }

    #[test]
    fn set_position_for_another_track_is_ignored_as_stale() {
        let state = playing_at(0, 10);
        assert!(
            plan(
                &MprisCommand::SetPosition {
                    track_path: "/org/mpris/MediaPlayer2/dunlin/track/999".to_string(),
                    micros: 1_000_000,
                },
                &state
            )
            .is_empty()
        );
    }

    #[test]
    fn set_position_outside_the_track_is_ignored() {
        let state = playing_at(0, 10);
        let path = track_path(&state.current_track().unwrap().id);
        assert!(
            plan(
                &MprisCommand::SetPosition {
                    track_path: path.clone(),
                    micros: -1,
                },
                &state
            )
            .is_empty()
        );
        assert!(
            plan(
                &MprisCommand::SetPosition {
                    track_path: path,
                    micros: 3_600_000_000,
                },
                &state
            )
            .is_empty()
        );
    }

    #[test]
    fn set_rate_lands_on_the_nearest_speed_the_player_can_play() {
        let state = playing_at(0, 0);
        assert_eq!(
            plan(&MprisCommand::SetRate(1.5), &state),
            vec![PlayerAction::SetSpeed(PlaybackSpeed::from_f32(1.5))]
        );
        // Off the grid, out of range, and the spec's "0.0 means pause" — none of which
        // may become a ratio the engine cannot play.
        assert_eq!(
            plan(&MprisCommand::SetRate(1.23), &state),
            vec![PlayerAction::SetSpeed(PlaybackSpeed::from_f32(1.25))]
        );
        assert_eq!(
            plan(&MprisCommand::SetRate(8.0), &state),
            vec![PlayerAction::SetSpeed(PlaybackSpeed::MAX)]
        );
        assert_eq!(
            plan(&MprisCommand::SetRate(0.0), &state),
            vec![PlayerAction::SetSpeed(PlaybackSpeed::MIN)]
        );
        // A rate set with nothing playing is still accepted: it is a property of the
        // player, not of the track (unlike Play/Next, which need something to act on).
        assert_eq!(
            plan(&MprisCommand::SetRate(2.0), &PlayerState::default()),
            vec![PlayerAction::SetSpeed(PlaybackSpeed::MAX)]
        );
    }

    #[test]
    fn set_volume_clamps_to_the_unit_range_and_stays_linear() {
        let state = playing_at(0, 0);
        // 0.4 goes through as 0.4: a linear gain in, a linear gain out, no dB curve.
        // (Our own slider would send 0.4 as -36 dB, i.e. gain 0.0158 — not this path.)
        assert_eq!(
            plan(&MprisCommand::SetVolume(0.4), &state),
            vec![PlayerAction::SetVolume(0.4)]
        );
        assert_ne!(
            plan(&MprisCommand::SetVolume(0.4), &state),
            vec![PlayerAction::SetVolume(app_core::volume::position_to_gain(
                0.4
            ))]
        );
        assert_eq!(
            plan(&MprisCommand::SetVolume(9.0), &state),
            vec![PlayerAction::SetVolume(1.0)]
        );
        assert_eq!(
            plan(&MprisCommand::SetVolume(-9.0), &state),
            vec![PlayerAction::SetVolume(0.0)]
        );
    }

    #[test]
    fn set_shuffle_turns_on_the_default_cycling_mode_and_off_turns_it_off() {
        let state = playing_at(0, 0);
        assert_eq!(
            plan(&MprisCommand::SetShuffle(true), &state),
            vec![PlayerAction::SetShuffle(ShuffleMode::Tracks)]
        );
        assert_eq!(
            plan(&MprisCommand::SetShuffle(false), &state),
            vec![PlayerAction::SetShuffle(ShuffleMode::Off)]
        );
    }

    #[test]
    fn set_loop_status_lands_on_the_matching_repeat_mode() {
        let state = playing_at(0, 0);
        assert_eq!(
            plan(&MprisCommand::SetLoopStatus(RepeatMode::All), &state),
            vec![PlayerAction::SetRepeat(RepeatMode::All)]
        );
        assert_eq!(
            plan(&MprisCommand::SetLoopStatus(RepeatMode::One), &state),
            vec![PlayerAction::SetRepeat(RepeatMode::One)]
        );
    }
}
