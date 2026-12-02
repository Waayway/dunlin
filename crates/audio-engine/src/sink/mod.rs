mod null_sink;
mod wav_sink;

pub use null_sink::NullSink;
pub use wav_sink::WavSink;

use crate::error::SinkError;
use crate::rates::RateSet;
use std::time::Duration;

/// An audio output. `write` applies back-pressure by returning the number of
/// samples actually accepted; the caller retries the remainder.
///
/// Not `Send`: a platform sink (`audio_cpal::CpalSink`, whose stream handle
/// is not always `Send`) is created and lives entirely on the `Engine`'s
/// dedicated playback thread via its `sink_factory` closure, which is `Send`
/// and crosses threads instead. That is the seam the Android output
/// (AAudio/Oboe, phase 9b) plugs into without this crate changing.
pub trait AudioSink {
    fn open(&mut self, sample_rate: u32, channels: u16) -> Result<(), SinkError>;

    /// The sample rates the output can run at for `channels`, when it can tell. The engine
    /// resamples to the rate [`RateSet::pick`](crate::RateSet::pick) chooses from this, so a
    /// device that refuses the track's own rate (a Mac whose default output moved to a 48 kHz
    /// only device) plays resampled instead of failing every track.
    ///
    /// Asked when a track loads and when the device changes, so it may query the device
    /// afresh each time. `None` (the default) means "anything goes": file and null sinks, or a
    /// sink that converts rates itself.
    fn supported_rates(&mut self, _channels: u16) -> Option<RateSet> {
        None
    }

    /// The name of the device actually in use, when the sink can tell — for a desktop
    /// sink this must already be the *resolved* name, never the literal "default", so a
    /// caller tracking "which output is this" cannot be handed a name that means
    /// something different every time the system default moves. `None` (the default)
    /// is right for a sink with no such concept at all (`NullSink`, `WavSink`) and is
    /// also what a caller sees before this sink has ever picked a real device.
    fn output_name(&self) -> Option<String> {
        None
    }

    /// Writes interleaved samples, returns how many were accepted (may be
    /// fewer than `samples.len()` under back-pressure).
    fn write(&mut self, samples: &[f32]) -> Result<usize, SinkError>;

    /// Output latency: samples already handed to `write` but not yet audible.
    fn latency(&self) -> Duration;

    fn close(&mut self);
}
