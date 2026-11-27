use super::command::TrackMeta;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    Playing,
    Paused,
    Stopped,
}

/// Events emitted from the playback thread. `Position` is throttled to
/// roughly 4 times a second while playing.
#[derive(Debug, Clone, PartialEq)]
pub enum EngineEvent {
    StateChanged(PlaybackState),
    Position(Duration),
    /// The current track's samples are exhausted. Followed immediately by
    /// `TrackStarted` when a `QueueNext`-ed track continues gaplessly,
    /// instead of a `StateChanged(Stopped)`.
    TrackEnded,
    TrackStarted {
        hint: TrackMeta,
    },
    Error(String),
    FormatChanged {
        sample_rate: u32,
        bit_depth: Option<u32>,
        channels: u16,
    },
}
