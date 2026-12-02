use super::command::TrackMeta;
use crate::loudness::LoudnessMeasurement;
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
    /// A track the engine was asked to measure reached its end, and this is what it
    /// measured. Emitted immediately before that track's `TrackEnded`, so a caller that
    /// keys a cache by "the track that is playing" is still looking at the right one.
    ///
    /// Only ever emitted for a track played through to its end: a `Load`, `Stop` or seek
    /// throws the half-finished measurement away rather than reporting the loudness of
    /// the part that happened to play.
    LoudnessMeasured(LoudnessMeasurement),
    Error(String),
    FormatChanged {
        sample_rate: u32,
        bit_depth: Option<u32>,
        channels: u16,
    },
    /// The resolved name of the output the sink actually has open, from
    /// [`crate::sink::AudioSink::output_name`] — emitted after every successful sink
    /// open and after a `SetDevice` that reopens it, but only when the name itself
    /// changed (a `None`-reporting sink, or the system default resolving to the same
    /// device it already was, emits this at most once). What a caller tracking "which
    /// output is this" (the per-output equalizer, Android's route callback) actually
    /// watches, rather than the raw device name `SetDevice` was given — that name can be
    /// `None` ("use the system default") or stale the moment the default moves.
    OutputChanged {
        name: Option<String>,
    },
}
