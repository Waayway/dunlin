use crate::engine::output_rate::OutputRatePolicy;
use crate::engine::track_gain::TrackGain;
use crate::equalizer::EqCurve;
use crate::loudness::LevelingSettings;
use crate::replaygain::ReplayGainSettings;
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
        gain: TrackGain,
    },
    /// Pre-opens the next track so the switch at end-of-stream is
    /// sample-exact (same rate/channels) or as small a gap as possible
    /// (differing rate/channels, which reopens the sink at the boundary).
    QueueNext {
        source: Box<dyn AudioSource>,
        hint: TrackMeta,
        gain: TrackGain,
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
    /// Loudness leveling: whether to pull untagged tracks towards a target, and which
    /// target. Applies from the next `Load`/`QueueNext` on, for the same reason
    /// `SetReplayGain` does — and it also decides whether the next track is *measured*
    /// (see [`EngineEvent::LoudnessMeasured`](super::EngineEvent)), since there is no
    /// point measuring for a feature that is switched off.
    SetLoudness(LevelingSettings),
    /// The parametric equalizer's curve, the pre-amp applied before it, and whether the
    /// automatic headroom is on. Unlike the two above it applies **immediately**, in the
    /// middle of a track: it is a stage on the output rather than a per-track multiplier,
    /// so dragging a point is audible while it is dragged. A flat curve
    /// (`EqCurve::is_flat`) and a zero pre-amp switch the stage off entirely, which is
    /// what makes Flat bit-identical to the engine before the equalizer existed —
    /// `auto_headroom` plays no part in that bypass either way, since there is nothing
    /// for it to attenuate. Off (the default), a boosted band keeps its own gain rather
    /// than being turned down to make room for itself; the stage's peak limiter is what
    /// then keeps a boosted, full-scale signal from clipping.
    SetEqualizer {
        curve: EqCurve,
        preamp_db: f32,
        auto_headroom: bool,
    },
    /// Applies at the next `Load`, which is where the sink is opened.
    SetOutputRatePolicy(OutputRatePolicy),
    /// How long a `QueueNext`-ed track should overlap the one playing, clamped to 12
    /// seconds. `Duration::ZERO` (the default) keeps every boundary gapless. Applies from
    /// the next boundary on: an overlap already running plays out as it started.
    SetCrossfade(Duration),
    /// Playback speed as a multiple of the recording's own tempo, clamped to
    /// [`crate::speed::MIN_SPEED`]`..=`[`crate::speed::MAX_SPEED`]. Applies
    /// **immediately**, mid-track, like `SetEqualizer` and for the same reason: it is a
    /// stage on the output (the resampler's ratio) rather than a per-track value fixed
    /// when the track was loaded.
    ///
    /// Pitch rises and falls with it — this is a resampling change, not a time stretch.
    /// `Position` events stay in **track time** regardless, so the seek bar, the track
    /// length and everything a caller derives from them (play reporting, scrobble
    /// thresholds) are unaffected by the speed; the wall-clock time a track now takes is
    /// its length divided by this.
    SetSpeed(f32),
}
