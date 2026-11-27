use crate::replaygain::ReplayGainInfo;
use crate::source::AudioSource;
use std::time::Duration;

/// Display metadata handed along with a `Load`; the engine does not
/// interpret it beyond echoing it back in a future `TrackStarted` event
/// (gapless queue, step 4).
#[derive(Debug, Clone, Default)]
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
    Play,
    Pause,
    Stop,
    Seek(Duration),
    SetVolume(f32),
    SetDevice(Option<String>),
}
