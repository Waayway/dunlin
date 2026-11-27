use std::future::Future;
use std::sync::mpsc::Receiver;

use crate::{CoreError, Quality, Track, TrackDuration};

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
        }
    }
}

/// Transport control over the current queue, plus a push stream of state snapshots.
pub trait Player: Send + Sync {
    fn load_queue(
        &self,
        tracks: Vec<Track>,
        start_index: usize,
    ) -> impl Future<Output = Result<(), CoreError>> + Send;
    fn play(&self) -> impl Future<Output = Result<(), CoreError>> + Send;
    fn pause(&self) -> impl Future<Output = Result<(), CoreError>> + Send;
    fn next(&self) -> impl Future<Output = Result<(), CoreError>> + Send;
    fn previous(&self) -> impl Future<Output = Result<(), CoreError>> + Send;
    fn seek(&self, position: TrackDuration) -> impl Future<Output = Result<(), CoreError>> + Send;
    fn set_volume(&self, volume: f32) -> impl Future<Output = Result<(), CoreError>> + Send;

    /// A snapshot of the current state.
    fn state(&self) -> PlayerState;

    /// A channel that receives a new snapshot after every state change.
    fn subscribe(&self) -> Receiver<PlayerState>;
}
