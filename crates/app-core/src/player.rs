use std::sync::mpsc::Receiver;

use crate::{BoxFuture, CoreError, PlayContext, Quality, StreamInfo, Track, TrackDuration};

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
    fn play(&self) -> BoxFuture<'_, Result<(), CoreError>>;
    fn pause(&self) -> BoxFuture<'_, Result<(), CoreError>>;
    fn next(&self) -> BoxFuture<'_, Result<(), CoreError>>;
    fn previous(&self) -> BoxFuture<'_, Result<(), CoreError>>;
    fn seek(&self, position: TrackDuration) -> BoxFuture<'_, Result<(), CoreError>>;
    fn set_volume(&self, volume: f32) -> BoxFuture<'_, Result<(), CoreError>>;

    /// A snapshot of the current state.
    fn state(&self) -> PlayerState;

    /// A channel that receives a new snapshot after every state change.
    fn subscribe(&self) -> Receiver<PlayerState>;
}
