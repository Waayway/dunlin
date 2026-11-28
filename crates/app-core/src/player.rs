use std::sync::mpsc::Receiver;

use crate::{
    BoxFuture, CoreError, PlayContext, Quality, RepeatMode, StreamInfo, Track, TrackDuration,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlaybackStatus {
    #[default]
    Stopped,
    Playing,
    Paused,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlayerState {
    pub queue: Vec<Track>,
    pub queue_index: Option<usize>,
    pub status: PlaybackStatus,
    pub position: TrackDuration,
    pub volume: f32,
    pub quality: Quality,
    /// The real format of what is currently playing (from the engine's decode), not the
    /// catalog's nominal `Track::quality` — `None` until the engine reports it.
    pub stream: Option<StreamInfo>,
    /// Set while the current track's stream is still being resolved/buffered.
    pub buffering: bool,
    /// The last transport/resolver/engine error, if any. Dismissible by the UI.
    pub error: Option<String>,
    /// Whether `queue` is in a shuffled order. The order it was loaded in is kept
    /// internally, so turning shuffle off restores it (see `Player::set_shuffle`).
    pub shuffle: bool,
    pub repeat: RepeatMode,
    /// What the queue was started from, as passed to `load_queue`. Carried in the
    /// snapshot so a consumer of `subscribe()` (the local play history) can record it
    /// without the player having to tell it separately.
    pub context: PlayContext,
}

impl PlayerState {
    pub fn current_track(&self) -> Option<&Track> {
        self.queue_index.and_then(|index| self.queue.get(index))
    }
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            queue: Vec::new(),
            queue_index: None,
            status: PlaybackStatus::default(),
            position: TrackDuration::ZERO,
            volume: 1.0,
            quality: Quality::Lossless,
            stream: None,
            buffering: false,
            error: None,
            shuffle: false,
            repeat: RepeatMode::default(),
            context: PlayContext::default(),
        }
    }
}

/// Transport control over the current queue, plus a push stream of state snapshots.
pub trait Player: Send + Sync {
    /// `context` is what the queue was started from (album/playlist/search/...), passed
    /// through unchanged to play reporting.
    fn load_queue(
        &self,
        tracks: Vec<Track>,
        start_index: usize,
        context: PlayContext,
    ) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Puts a saved queue back, **paused and unresolved**: no stream is fetched and
    /// nothing is sent to the audio device, so restoring at startup costs no network
    /// call and no TIDAL request. The first `play()` resolves the current track.
    ///
    /// Separate from `load_queue` because `load_queue` means "the user picked this, play
    /// it"; this means "this is where you were". Defaulted to `load_queue`'s behaviour
    /// minus the position for implementations with nothing to be lazy about.
    fn restore_queue(
        &self,
        tracks: Vec<Track>,
        start_index: usize,
        context: PlayContext,
        position: TrackDuration,
    ) -> BoxFuture<'_, Result<(), CoreError>>;

    fn play(&self) -> BoxFuture<'_, Result<(), CoreError>>;
    fn pause(&self) -> BoxFuture<'_, Result<(), CoreError>>;
    fn next(&self) -> BoxFuture<'_, Result<(), CoreError>>;
    fn previous(&self) -> BoxFuture<'_, Result<(), CoreError>>;
    fn seek(&self, position: TrackDuration) -> BoxFuture<'_, Result<(), CoreError>>;
    fn set_volume(&self, volume: f32) -> BoxFuture<'_, Result<(), CoreError>>;

    /// Inserts `tracks` directly after the current one. With an empty queue this
    /// behaves like `load_queue` (the tracks become the queue and start playing),
    /// since "play next" with nothing playing has no other sensible meaning.
    fn enqueue_next(&self, tracks: Vec<Track>) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Appends `tracks` to the end of the queue (same empty-queue behaviour as
    /// `enqueue_next`).
    fn enqueue_last(&self, tracks: Vec<Track>) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Drops the queue entry at `index`; out-of-range indices are a no-op. Removing
    /// the track that is playing moves playback onto whatever takes its place.
    fn remove_from_queue(&self, index: usize) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Reorders the queue, keeping playback on the same track it was on.
    fn move_in_queue(&self, from: usize, to: usize) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Drops everything after the current track, which keeps playing.
    fn clear_queue_after_current(&self) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Starts playing the queue entry at `index`; out-of-range indices are a no-op.
    fn jump_to(&self, index: usize) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Shuffles the pending queue (the current track stays put, at the front of the
    /// new order) or restores the order the queue was loaded in.
    fn set_shuffle(&self, shuffle: bool) -> BoxFuture<'_, Result<(), CoreError>>;
    fn set_repeat(&self, repeat: RepeatMode) -> BoxFuture<'_, Result<(), CoreError>>;

    /// A snapshot of the current state.
    fn state(&self) -> PlayerState;

    /// A channel that receives a new snapshot after every state change.
    fn subscribe(&self) -> Receiver<PlayerState>;
}
