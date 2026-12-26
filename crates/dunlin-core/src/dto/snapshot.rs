use app_core::volume::gain_to_position;

use super::{QueueItem, QueueOrigin, QueueSlot, RepeatMode, ShuffleMode, SleepTimer, Track};

/// What the transport is doing. `Buffering` is its own status here, where
/// [`app_core::PlayerState`] carries it as a separate flag, because a shell renders it
/// as a third state of one spinner rather than as an overlay on two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlaybackStatus {
    #[default]
    Idle,
    Playing,
    Paused,
    Buffering,
}

/// The whole player snapshot, as one immutable value.
///
/// Pushed to a [`PlayerListener`](crate::PlayerListener) after every change, so a mini
/// player, a player bar and a Now Playing screen can never disagree.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerSnapshot {
    pub status: PlaybackStatus,
    pub current: Option<Track>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub shuffle: ShuffleMode,
    pub repeat: RepeatMode,
    /// F-24. `1.0` is the recording's own tempo; see `app_core::PlayerState::speed`'s
    /// own doc for why this is live state and not a persisted setting.
    pub speed: f32,
    /// `0.0..=1.0` along the volume *curve*, not a linear gain and not a percentage —
    /// `app_core::volume` owns the conversion and the engine is the only thing that
    /// sees the gain.
    pub volume_position: f32,
    pub sleep_timer: SleepTimer,
    /// Seconds left on the armed timer, for the countdown readout.
    pub sleep_remaining_secs: Option<u64>,
    /// Tracks the user queued by hand; they play before the context continues.
    pub user_queue: Vec<QueueItem>,
    /// The rest of the album/playlist/radio that is playing.
    pub context_queue: Vec<QueueItem>,
    pub context_label: String,
    /// The last transport/resolver/engine error. A shell shows it and may dismiss it;
    /// it is *not* a failed call, which is why it is a field and not a `Result`.
    pub error: Option<String>,
}

impl Default for PlayerSnapshot {
    fn default() -> Self {
        Self {
            status: PlaybackStatus::default(),
            current: None,
            position_ms: 0,
            duration_ms: 0,
            shuffle: ShuffleMode::default(),
            repeat: RepeatMode::default(),
            speed: app_core::PlaybackSpeed::NORMAL.as_f32(),
            volume_position: app_core::volume::DEFAULT_POSITION,
            sleep_timer: SleepTimer::default(),
            sleep_remaining_secs: None,
            user_queue: Vec::new(),
            context_queue: Vec::new(),
            context_label: String::new(),
            error: None,
        }
    }
}

impl PlayerSnapshot {
    /// Builds the snapshot from the player's own state plus the sleep timer's, which is
    /// the facade's and not the player's.
    pub(crate) fn build(
        state: &app_core::PlayerState,
        sleep_timer: SleepTimer,
        sleep_remaining_secs: Option<u64>,
    ) -> Self {
        let current = state.current_track().cloned().map(Track::from);
        let past_current = state
            .queue_index
            .map_or(state.queue.len(), |index| index + 1);
        Self {
            status: status_of(state),
            duration_ms: current.as_ref().map_or(0, |track| track.duration_ms),
            current,
            position_ms: state.position.as_secs() * 1_000,
            shuffle: state.shuffle.into(),
            repeat: state.repeat.into(),
            speed: state.speed.as_f32(),
            volume_position: gain_to_position(state.volume),
            sleep_timer,
            sleep_remaining_secs,
            user_queue: items(state.user_queue.iter().cloned(), QueueSlot::User, 0, |_| {
                QueueOrigin::User
            }),
            context_queue: items(
                state.queue.iter().skip(past_current).cloned(),
                QueueSlot::Context,
                past_current,
                |index| state.queue_origin(index).into(),
            ),
            context_label: state.context_title.clone().unwrap_or_default(),
            error: state.error.clone(),
        }
    }
}

fn status_of(state: &app_core::PlayerState) -> PlaybackStatus {
    if state.buffering {
        return PlaybackStatus::Buffering;
    }
    match state.status {
        app_core::PlaybackStatus::Stopped => PlaybackStatus::Idle,
        app_core::PlaybackStatus::Playing => PlaybackStatus::Playing,
        app_core::PlaybackStatus::Paused => PlaybackStatus::Paused,
    }
}

/// Numbers the slots from `offset`, so a context-queue entry id names its index in the
/// *whole* queue and not in the tail the snapshot shows. `origin` is keyed the same way,
/// by the full-queue index, so the context queue's autoplay tail (F-17) is tagged
/// correctly even though the snapshot only ever shows the part after `offset`.
fn items(
    tracks: impl Iterator<Item = app_core::Track>,
    slot: fn(usize) -> QueueSlot,
    offset: usize,
    origin: impl Fn(usize) -> QueueOrigin,
) -> Vec<QueueItem> {
    tracks
        .enumerate()
        .map(|(index, track)| QueueItem {
            entry_id: slot(offset + index).entry_id(),
            track: track.into(),
            origin: origin(offset + index),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::{
        AlbumId, ArtistId, PlayerState, Quality, Track, TrackDuration, TrackId, TrackMeta,
    };

    fn track(id: &str) -> Track {
        Track {
            id: TrackId::new(id),
            title: id.to_string(),
            artist_id: ArtistId::new("artist"),
            artist_name: "Artist".to_string(),
            album_id: AlbumId::new("album"),
            album_title: "Album".to_string(),
            track_number: 1,
            disc_number: 1,
            duration: TrackDuration::from_secs(200),
            quality: Quality::Lossless,
            explicit: false,
            ai: false,
            cover: None,
            meta: TrackMeta::default(),
        }
    }

    /// F-17: the context queue's own origin, carried through by the full-queue index
    /// rather than defaulting every entry to `Context`.
    #[test]
    fn the_context_queue_carries_its_own_origin_by_index() {
        let state = PlayerState {
            queue: vec![track("a"), track("b"), track("c")],
            queue_origins: vec![
                app_core::QueueOrigin::Context,
                app_core::QueueOrigin::Context,
                app_core::QueueOrigin::Autoplay,
            ],
            queue_index: Some(0),
            ..PlayerState::default()
        };
        let snapshot = PlayerSnapshot::build(&state, SleepTimer::Off, None);
        assert_eq!(
            snapshot
                .context_queue
                .iter()
                .map(|item| item.origin)
                .collect::<Vec<_>>(),
            vec![QueueOrigin::Context, QueueOrigin::Autoplay],
            "the Recommended sub-heading's split point"
        );
    }

    #[test]
    fn the_user_queue_is_always_user_origin() {
        let state = PlayerState {
            user_queue: vec![track("a")],
            ..PlayerState::default()
        };
        let snapshot = PlayerSnapshot::build(&state, SleepTimer::Off, None);
        assert_eq!(snapshot.user_queue[0].origin, QueueOrigin::User);
    }
}
