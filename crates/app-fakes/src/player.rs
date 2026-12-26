use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

use app_core::{
    BoxFuture, CoreError, OutputInfo, PlayContext, PlaybackStatus, Player, PlayerState, RepeatMode,
    ShuffleMode, Track, TrackDuration,
};

use crate::fake_queue::Edit;

struct Inner {
    state: PlayerState,
    /// The queue order from before shuffle was turned on — `Some` exactly while
    /// shuffle is on (see `fake_queue::Edit`).
    unshuffled: Option<Vec<Track>>,
    subscribers: Vec<Sender<PlayerState>>,
}

/// An in-memory `Player` that mutates a local `PlayerState` instantly, with no real
/// audio output. Good enough to drive the player bar in the UI and in screenshots.
pub struct FakePlayer {
    inner: Mutex<Inner>,
    /// How many times `state()` has deep-cloned the snapshot — a counter rather than an
    /// assertion in `state()` itself, so a test can prove a render path reads a cached
    /// snapshot instead of asking the player again on every repaint (F-9).
    state_calls: AtomicUsize,
}

/// Seeds a `FakePlayer`'s initial state for screenshotting the player bar's playing/
/// buffering/error/long-title/AI UI without a real engine — `dunlin --fake-player-playing`/
/// `--fake-player-buffering`/`--fake-player-error`/`--fake-player-long-title`/
/// `--fake-player-ai`.
#[derive(Debug, Clone, Default)]
pub struct PlayerSim {
    /// Starts on an ordinary playing track, with nothing else simulated — for
    /// screenshots that need the player bar live without depending on a
    /// window-width-sensitive sequence of clicks to reach it (e.g. the responsive
    /// layout shots in phase 5d, taken at several `--width`s).
    pub playing: bool,
    pub buffering: bool,
    pub error: Option<String>,
    /// Swaps the placeholder track's title and artist name for deliberately long ones,
    /// to prove the player bar's title truncates to one line instead of wrapping (the
    /// bug the owner's screenshot showed, phase 5d) and that a track row's fixed-width
    /// columns (heart/quality/duration/buttons/menu) never get pushed off the window
    /// by a long title or artist name (phase 6e).
    pub long_title: bool,
    /// Flags the placeholder track AI-generated, so the player bar and Now Playing view
    /// can be screenshotted with the badge live without a click sequence that would
    /// have to be redone per `--width` (phase 6h) — the same reasoning as `playing`.
    pub ai: bool,
    /// Seeds `PlayerState.current_output`, for screenshotting the Equalizer section's
    /// Output row and Editing selector (phase 16) without a real engine/device to
    /// report one — nothing else in `--fake` mode ever calls `set_output_hint`.
    pub current_output: Option<app_core::OutputInfo>,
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
        if (sim.playing || sim.buffering || sim.error.is_some() || sim.long_title || sim.ai)
            && let Some(mut track) = crate::data::build_tracks().into_iter().next()
        {
            if sim.long_title {
                track.title =
                    "Keter Qualities (feat. The Stupendium, ZaBlackRose and a Very Long List \
                     of Collaborators Who All Insisted on a Credit)"
                        .to_string();
                track.artist_name =
                    "The Stupendium, ZaBlackRose, Glass Horizon and the Rest of the Collective"
                        .to_string();
            }
            if sim.ai {
                track.ai = true;
            }
            state.queue = vec![track];
            state.queue_index = Some(0);
            state.status = PlaybackStatus::Playing;
        }
        state.buffering = sim.buffering;
        state.error = sim.error;
        state.current_output = sim.current_output;
        Self {
            inner: Mutex::new(Inner {
                state,
                unshuffled: None,
                subscribers: Vec::new(),
            }),
            state_calls: AtomicUsize::new(0),
        }
    }
    pub fn new() -> Self {
        Self::default()
    }

    /// How many times `state()` has been called, for a test to assert a render path
    /// stopped asking the player again on every repaint (F-9) rather than reading the
    /// snapshot a caller already cached.
    pub fn state_calls(&self) -> usize {
        self.state_calls.load(Ordering::Relaxed)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    fn mutate(&self, f: impl FnOnce(&mut PlayerState)) {
        self.edit(|edit| f(edit.state));
    }

    /// `mutate` with the pre-shuffle order in reach, for the queue operations that
    /// have to keep it in step (`fake_queue::Edit`).
    fn edit(&self, f: impl FnOnce(&mut Edit<'_>)) {
        let mut inner = self.lock();
        let Inner {
            state, unshuffled, ..
        } = &mut *inner;
        f(&mut Edit { state, unshuffled });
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
        context: PlayContext,
        context_title: String,
    ) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            if tracks.is_empty() {
                // Same empty-player state as `playback::EnginePlayer`'s own
                // `load_queue([])` (D26): sign-out and "the queue is now genuinely
                // empty" both load nothing, and nothing about the track that used to
                // be loaded should linger (the error banner, a stale cover/stream).
                self.mutate(|state| *state = PlayerState::default());
                return Ok(());
            }
            self.edit(|edit| edit.load(tracks, start_index));
            self.mutate(|state| {
                state.context = context;
                state.context_title = (!context_title.is_empty()).then_some(context_title);
            });
            Ok(())
        })
    }

    fn restore_queue(
        &self,
        tracks: Vec<Track>,
        start_index: usize,
        _context: PlayContext,
        context_title: String,
        user_queue: Vec<Track>,
        position: TrackDuration,
    ) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            if tracks.is_empty() {
                return Ok(());
            }
            self.edit(|edit| {
                edit.restore(tracks, start_index, user_queue);
                edit.state.context_title = (!context_title.is_empty()).then_some(context_title);
                edit.state.position = position;
                // Paused, not playing: coming back to the app must not start making
                // noise on its own.
                edit.state.status = PlaybackStatus::Paused;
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
            self.edit(|edit| edit.skip_next());
            Ok(())
        })
    }

    fn previous(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.edit(|edit| edit.previous());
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

    fn set_speed(&self, speed: app_core::PlaybackSpeed) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            // Visible in the state, like the real player's — the fake has no engine to
            // play anything faster, so the state *is* the whole effect.
            self.mutate(|state| state.speed = speed);
            Ok(())
        })
    }

    fn enqueue_next(&self, tracks: Vec<Track>) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.edit(|edit| {
                edit.enqueue_next(tracks);
            });
            Ok(())
        })
    }

    fn enqueue_last(&self, tracks: Vec<Track>) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.edit(|edit| {
                edit.enqueue_last(tracks);
            });
            Ok(())
        })
    }

    fn remove_from_queue(&self, index: usize) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.edit(|edit| edit.remove(index));
            if self.state().current_track().is_none() {
                // Same reasoning as `load_queue([])` (D26): removing the last track
                // the queue had left must not leave the player bar showing it.
                self.mutate(|state| *state = PlayerState::default());
            }
            Ok(())
        })
    }

    fn move_in_queue(&self, from: usize, to: usize) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.edit(|edit| edit.move_track(from, to));
            Ok(())
        })
    }

    fn clear_queue_after_current(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.edit(|edit| edit.clear_after_current());
            Ok(())
        })
    }

    fn jump_to(&self, index: usize) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.edit(|edit| edit.jump_to(index));
            Ok(())
        })
    }

    fn set_shuffle(&self, mode: ShuffleMode) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.edit(|edit| edit.set_shuffle(mode));
            Ok(())
        })
    }

    fn reshuffle(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.edit(|edit| edit.reshuffle());
            Ok(())
        })
    }

    fn set_repeat(&self, repeat: RepeatMode) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.mutate(|state| state.repeat = repeat);
            Ok(())
        })
    }

    fn clear_user_queue(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.edit(|edit| edit.clear_user_queue());
            Ok(())
        })
    }

    fn remove_from_user_queue(&self, index: usize) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.edit(|edit| edit.remove_from_user_queue(index));
            Ok(())
        })
    }

    fn move_in_user_queue(&self, from: usize, to: usize) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.edit(|edit| edit.move_in_user_queue(from, to));
            Ok(())
        })
    }

    fn jump_to_user_queue(&self, index: usize) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.edit(|edit| edit.jump_to_user_queue(index));
            Ok(())
        })
    }

    fn state(&self) -> PlayerState {
        self.state_calls.fetch_add(1, Ordering::Relaxed);
        self.lock().state.clone()
    }

    fn subscribe(&self) -> Receiver<PlayerState> {
        let (sender, receiver) = channel();
        self.lock().subscribers.push(sender);
        receiver
    }

    fn set_output_hint(&self, output: Option<OutputInfo>) {
        self.mutate(|state| state.current_output = output);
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

        pollster::block_on(player.load_queue(tracks, 0, PlayContext::None, String::new())).unwrap();
        pollster::block_on(player.play()).unwrap();

        let state = player.state();
        assert_eq!(state.status, PlaybackStatus::Playing);
        assert_eq!(state.current_track(), Some(&first));
    }

    #[test]
    fn pause_after_play_sets_status_paused() {
        let player = FakePlayer::new();
        pollster::block_on(player.load_queue(build_tracks(), 0, PlayContext::None, String::new()))
            .unwrap();
        pollster::block_on(player.play()).unwrap();
        pollster::block_on(player.pause()).unwrap();
        assert_eq!(player.state().status, PlaybackStatus::Paused);
    }

    #[test]
    fn next_and_previous_move_the_queue_index_and_reset_position() {
        let player = FakePlayer::new();
        pollster::block_on(player.load_queue(build_tracks(), 0, PlayContext::None, String::new()))
            .unwrap();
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
        pollster::block_on(player.load_queue(tracks, last, PlayContext::None, String::new()))
            .unwrap();
        pollster::block_on(player.next()).unwrap();
        assert_eq!(player.state().queue_index, Some(last));
    }

    /// D26: `load_queue([])` is what sign-out and "the queue is now genuinely empty"
    /// both load — the resulting state must look like a fresh, idle player, not keep
    /// anything about whatever track used to be current.
    #[test]
    fn loading_an_empty_queue_clears_everything_about_the_current_track() {
        let player = FakePlayer::new();
        pollster::block_on(player.load_queue(build_tracks(), 0, PlayContext::None, String::new()))
            .unwrap();
        pollster::block_on(player.play()).unwrap();
        pollster::block_on(player.set_volume(0.4)).unwrap();

        pollster::block_on(player.load_queue(Vec::new(), 0, PlayContext::None, String::new()))
            .unwrap();

        let state = player.state();
        assert_eq!(state.current_track(), None);
        assert!(state.queue.is_empty());
        assert_eq!(state.queue_index, None);
        assert_eq!(state.status, PlaybackStatus::Stopped);
        assert_eq!(state.position, TrackDuration::ZERO);
    }

    /// D26: removing the last track a queue had left must land on the same empty
    /// state as `load_queue([])`, not just an empty `queue` Vec with stale
    /// status/position/error sitting next to it.
    #[test]
    fn removing_the_last_track_clears_everything_about_the_current_track() {
        let player = FakePlayer::new();
        let only = vec![build_tracks()[0].clone()];
        pollster::block_on(player.load_queue(only, 0, PlayContext::None, String::new())).unwrap();
        pollster::block_on(player.play()).unwrap();

        pollster::block_on(player.remove_from_queue(0)).unwrap();

        let state = player.state();
        assert_eq!(state.current_track(), None);
        assert!(state.queue.is_empty());
        assert_eq!(state.queue_index, None);
        assert_eq!(state.status, PlaybackStatus::Stopped);
    }

    #[test]
    fn seek_clamps_to_track_duration() {
        let player = FakePlayer::new();
        let tracks = build_tracks();
        let duration = tracks[0].duration;
        pollster::block_on(player.load_queue(tracks, 0, PlayContext::None, String::new())).unwrap();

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
    fn enqueue_next_and_last_land_in_the_user_queue() {
        let player = FakePlayer::new();
        let tracks = build_tracks();
        pollster::block_on(player.load_queue(
            tracks[..2].to_vec(),
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();

        let extra = tracks[4].clone();
        pollster::block_on(player.enqueue_next(vec![extra.clone()])).unwrap();
        let state = player.state();
        assert_eq!(state.user_queue, vec![extra]);
        assert_eq!(state.queue, tracks[..2], "the context is untouched");
        assert_eq!(state.queue_index, Some(0));

        let tail = tracks[5].clone();
        pollster::block_on(player.enqueue_last(vec![tail.clone()])).unwrap();
        assert_eq!(player.state().user_queue.last(), Some(&tail));
    }

    #[test]
    fn the_user_queue_plays_before_the_rest_of_the_context() {
        let player = FakePlayer::new();
        let tracks = build_tracks();
        pollster::block_on(player.load_queue(
            tracks[..2].to_vec(),
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        let extra = tracks[4].clone();
        pollster::block_on(player.enqueue_last(vec![extra.clone()])).unwrap();

        pollster::block_on(player.next()).unwrap();
        let state = player.state();
        assert_eq!(state.current_track(), Some(&extra));
        assert!(state.user_queue.is_empty(), "it is removed once played");
        assert_eq!(
            state.queue_index,
            Some(0),
            "the context has not advanced yet"
        );

        pollster::block_on(player.next()).unwrap();
        assert_eq!(player.state().current_track(), Some(&tracks[1]));
        assert_eq!(player.state().queue_index, Some(1));
    }

    #[test]
    fn jump_to_user_queue_plays_that_entry() {
        let player = FakePlayer::new();
        let tracks = build_tracks();
        pollster::block_on(player.load_queue(
            tracks[..2].to_vec(),
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        pollster::block_on(player.enqueue_last(vec![tracks[3].clone(), tracks[4].clone()]))
            .unwrap();

        pollster::block_on(player.jump_to_user_queue(1)).unwrap();
        let state = player.state();
        assert_eq!(state.current_track(), Some(&tracks[4]));
        assert!(state.user_queue.is_empty());
    }

    #[test]
    fn removing_the_playing_track_moves_onto_the_next_one() {
        let player = FakePlayer::new();
        let tracks = build_tracks();
        pollster::block_on(player.load_queue(
            tracks[..3].to_vec(),
            1,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();

        pollster::block_on(player.remove_from_queue(1)).unwrap();
        let state = player.state();
        assert_eq!(state.queue.len(), 2);
        assert_eq!(state.current_track(), Some(&tracks[2]));
    }

    #[test]
    fn moving_and_jumping_keep_the_queue_consistent() {
        let player = FakePlayer::new();
        let tracks = build_tracks();
        pollster::block_on(player.load_queue(
            tracks[..3].to_vec(),
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();

        pollster::block_on(player.move_in_queue(0, 2)).unwrap();
        assert_eq!(player.state().queue_index, Some(2));
        assert_eq!(player.state().current_track(), Some(&tracks[0]));

        pollster::block_on(player.jump_to(0)).unwrap();
        assert_eq!(player.state().current_track(), Some(&tracks[1]));
    }

    #[test]
    fn clear_after_current_leaves_only_the_playing_track() {
        let player = FakePlayer::new();
        pollster::block_on(player.load_queue(build_tracks(), 1, PlayContext::None, String::new()))
            .unwrap();
        pollster::block_on(player.clear_queue_after_current()).unwrap();
        let state = player.state();
        assert_eq!(state.queue.len(), 2);
        assert_eq!(state.queue_index, Some(1));
    }

    #[test]
    fn shuffle_keeps_the_current_track_and_unshuffle_restores_the_order() {
        let player = FakePlayer::new();
        let tracks = build_tracks();
        pollster::block_on(player.load_queue(tracks.clone(), 2, PlayContext::None, String::new()))
            .unwrap();

        pollster::block_on(player.set_shuffle(ShuffleMode::Tracks)).unwrap();
        let shuffled = player.state();
        assert_eq!(shuffled.shuffle, ShuffleMode::Tracks);
        assert_eq!(shuffled.queue_index, Some(0));
        assert_eq!(shuffled.current_track(), Some(&tracks[2]));
        assert_eq!(shuffled.queue.len(), tracks.len());

        pollster::block_on(player.set_shuffle(ShuffleMode::Off)).unwrap();
        let restored = player.state();
        assert_eq!(restored.shuffle, ShuffleMode::Off);
        assert_eq!(restored.queue, tracks);
        assert_eq!(restored.current_track(), Some(&tracks[2]));
    }

    #[test]
    fn repeat_all_wraps_at_both_ends_and_off_does_not() {
        let player = FakePlayer::new();
        let tracks = build_tracks();
        let last = tracks.len() - 1;
        pollster::block_on(player.load_queue(tracks, last, PlayContext::None, String::new()))
            .unwrap();

        pollster::block_on(player.next()).unwrap();
        assert_eq!(player.state().queue_index, Some(last));

        pollster::block_on(player.set_repeat(RepeatMode::All)).unwrap();
        assert_eq!(player.state().repeat, RepeatMode::All);
        pollster::block_on(player.next()).unwrap();
        assert_eq!(player.state().queue_index, Some(0));
        pollster::block_on(player.previous()).unwrap();
        assert_eq!(player.state().queue_index, Some(last));
    }

    #[test]
    fn subscribers_receive_state_after_mutation() {
        let player = FakePlayer::new();
        let receiver = player.subscribe();
        pollster::block_on(player.load_queue(build_tracks(), 0, PlayContext::None, String::new()))
            .unwrap();
        pollster::block_on(player.play()).unwrap();

        let mut last = None;
        while let Ok(state) = receiver.try_recv() {
            last = Some(state);
        }
        assert_eq!(last.unwrap().status, PlaybackStatus::Playing);
    }
}
