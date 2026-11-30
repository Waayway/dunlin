use crate::engine::output_rate::OutputRatePolicy;
use crate::replaygain::{ReplayGainInfo, ReplayGainSettings};
use crate::source::AudioSource;
use std::time::Duration;

/// Display metadata handed along with a `Load`/`QueueNext`; the engine does
/// not interpret it beyond echoing it back in a `TrackStarted` event.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrackMeta {
    pub title: Option<String>,
    pub duration_hint: Option<Duration>,
}

/// Transport commands sent to the playback thread. Sending never blocks the
/// caller; the worker thread applies them in order.
pub enum Command {
    Load {
        source: Box<dyn AudioSource>,
        hint: TrackMeta,
        gain: Option<ReplayGainInfo>,
    },
    /// Pre-opens the next track so the switch at end-of-stream is
    /// sample-exact (same rate/channels) or as small a gap as possible
    /// (differing rate/channels, which reopens the sink at the boundary).
    QueueNext {
        source: Box<dyn AudioSource>,
        hint: TrackMeta,
        gain: Option<ReplayGainInfo>,
    },
    Play,
    Pause,
    Stop,
    Seek(Duration),
    SetVolume(f32),
    SetDevice(Option<String>),
    /// Applies from the next `Load`/`QueueNext` on: the gain of a track already
    /// decoding was fixed when it was loaded.
    SetReplayGain(ReplayGainSettings),
    /// Applies at the next `Load`, which is where the sink is opened.
    SetOutputRatePolicy(OutputRatePolicy),
    /// How long a `QueueNext`-ed track should overlap the one playing, clamped to 12
    /// seconds. `Duration::ZERO` (the default) keeps every boundary gapless. Applies from
    /// the next boundary on: an overlap already running plays out as it started.
    SetCrossfade(Duration),
}
