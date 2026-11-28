use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};

use app_core::{
    BoxFuture, CoreError, PlayContext, PlaybackStatus, Player, PlayerState, Track, TrackDuration,
};

struct Inner {
    state: PlayerState,
    subscribers: Vec<Sender<PlayerState>>,
}

/// An in-memory `Player` that mutates a local `PlayerState` instantly, with no real
/// audio output. Good enough to drive the player bar in the UI and in screenshots.
pub struct FakePlayer {
    inner: Mutex<Inner>,
}

/// Seeds a `FakePlayer`'s initial state for screenshotting the player bar's buffering/
/// error UI without a real engine — `dunlin --fake-player-buffering`/`--fake-player-error`.
#[derive(Debug, Clone, Default)]
pub struct PlayerSim {
    pub buffering: bool,
    pub error: Option<String>,
}

impl Default for FakePlayer {
    fn default() -> Self {
        Self::with_sim(PlayerSim::default())
    }
}

impl FakePlayer {
    /// Builds a player already "playing" a placeholder track with `sim`'s buffering/
    /// error applied, so the player bar has something to show immediately — plain
    /// `FakePlayer::new()` (via `PlayerSim::default()`) stays an empty, idle player.
    pub fn with_sim(sim: PlayerSim) -> Self {
        let mut state = PlayerState::default();
        if (sim.buffering || sim.error.is_some())
            && let Some(track) = crate::data::build_tracks().into_iter().next()
        {
            state.queue = vec![track];
            state.queue_index = Some(0);
            state.status = PlaybackStatus::Playing;
        }
        state.buffering = sim.buffering;
        state.error = sim.error;
        Self {
            inner: Mutex::new(Inner {
                state,
                subscribers: Vec::new(),
            }),
        }
    }
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    fn mutate(&self, f: impl FnOnce(&mut PlayerState)) {
        let mut inner = self.lock();
        f(&mut inner.state);
        let snapshot = inner.state.clone();
        inner
            .subscribers
            .retain(|sender| sender.send(snapshot.clone()).is_ok());
    }
}

impl Player for FakePlayer {
    fn load_queue(
        &self,
        tracks: Vec<Track>,
        start_index: usize,
        _context: PlayContext,
    ) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.mutate(|state| {
                state.queue_index = if tracks.is_empty() {
                    None
                } else {
                    Some(start_index.min(tracks.len() - 1))
                };
                state.queue = tracks;
                state.position = TrackDuration::ZERO;
            });
            Ok(())
        })
    }

    fn play(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            if self.state().current_track().is_none() {
                return Err(CoreError::Unavailable("no track queued".to_string()));
            }
            self.mutate(|state| state.status = PlaybackStatus::Playing);
            Ok(())
        })
    }

    fn pause(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.mutate(|state| state.status = PlaybackStatus::Paused);
            Ok(())
        })
    }

    fn next(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.mutate(|state| {
                if let Some(index) = state.queue_index {
                    state.queue_index = Some((index + 1).min(state.queue.len().saturating_sub(1)));
                    state.position = TrackDuration::ZERO;
                }
            });
            Ok(())
        })
    }

    fn previous(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.mutate(|state| {
                if let Some(index) = state.queue_index {
                    state.queue_index = Some(index.saturating_sub(1));
                    state.position = TrackDuration::ZERO;
                }
            });
            Ok(())
        })
    }

    fn seek(&self, position: TrackDuration) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.mutate(|state| {
                let clamped = match state.current_track() {
                    Some(track) => position.min(track.duration),
                    None => TrackDuration::ZERO,
                };
                state.position = clamped;
            });
            Ok(())
        })
    }

    fn set_volume(&self, volume: f32) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.mutate(|state| state.volume = volume.clamp(0.0, 1.0));
            Ok(())
        })
    }

    fn state(&self) -> PlayerState {
        self.lock().state.clone()
    }

    fn subscribe(&self) -> Receiver<PlayerState> {
        let (sender, receiver) = channel();
        self.lock().subscribers.push(sender);
        receiver
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::build_tracks;

    #[test]
    fn play_without_a_queue_is_an_error() {
        let player = FakePlayer::new();
        assert!(matches!(
            pollster::block_on(player.play()),
            Err(CoreError::Unavailable(_))
        ));
    }

    #[test]
    fn load_queue_then_play_sets_the_current_track_and_status() {
        let player = FakePlayer::new();
        let tracks = build_tracks();
        let first = tracks[0].clone();

        pollster::block_on(player.load_queue(tracks, 0, PlayContext::None)).unwrap();
        pollster::block_on(player.play()).unwrap();

        let state = player.state();
        assert_eq!(state.status, PlaybackStatus::Playing);
        assert_eq!(state.current_track(), Some(&first));
    }

    #[test]
    fn pause_after_play_sets_status_paused() {
        let player = FakePlayer::new();
        pollster::block_on(player.load_queue(build_tracks(), 0, PlayContext::None)).unwrap();
        pollster::block_on(player.play()).unwrap();
        pollster::block_on(player.pause()).unwrap();
        assert_eq!(player.state().status, PlaybackStatus::Paused);
    }

    #[test]
    fn next_and_previous_move_the_queue_index_and_reset_position() {
        let player = FakePlayer::new();
        pollster::block_on(player.load_queue(build_tracks(), 0, PlayContext::None)).unwrap();
        pollster::block_on(player.seek(TrackDuration::from_secs(30))).unwrap();

        pollster::block_on(player.next()).unwrap();
        let state = player.state();
        assert_eq!(state.queue_index, Some(1));
        assert_eq!(state.position, TrackDuration::ZERO);

        pollster::block_on(player.previous()).unwrap();
        assert_eq!(player.state().queue_index, Some(0));
    }

    #[test]
    fn next_at_the_end_of_the_queue_does_not_overflow() {
        let player = FakePlayer::new();
        let tracks = build_tracks();
        let last = tracks.len() - 1;
        pollster::block_on(player.load_queue(tracks, last, PlayContext::None)).unwrap();
        pollster::block_on(player.next()).unwrap();
        assert_eq!(player.state().queue_index, Some(last));
    }

    #[test]
    fn seek_clamps_to_track_duration() {
        let player = FakePlayer::new();
        let tracks = build_tracks();
        let duration = tracks[0].duration;
        pollster::block_on(player.load_queue(tracks, 0, PlayContext::None)).unwrap();

        pollster::block_on(
            player.seek(
                duration
                    .as_secs()
                    .checked_add(500)
                    .map(TrackDuration::from_secs)
                    .unwrap(),
            ),
        )
        .unwrap();
        assert_eq!(player.state().position, duration);
    }

    #[test]
    fn set_volume_clamps_to_unit_range() {
        let player = FakePlayer::new();
        pollster::block_on(player.set_volume(2.0)).unwrap();
        assert_eq!(player.state().volume, 1.0);
        pollster::block_on(player.set_volume(-1.0)).unwrap();
        assert_eq!(player.state().volume, 0.0);
    }

    #[test]
    fn subscribers_receive_state_after_mutation() {
        let player = FakePlayer::new();
        let receiver = player.subscribe();
        pollster::block_on(player.load_queue(build_tracks(), 0, PlayContext::None)).unwrap();
        pollster::block_on(player.play()).unwrap();

        let mut last = None;
        while let Ok(state) = receiver.try_recv() {
            last = Some(state);
        }
        assert_eq!(last.unwrap().status, PlaybackStatus::Playing);
    }
}
