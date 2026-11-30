mod null_sink;
mod wav_sink;

pub use null_sink::NullSink;
pub use wav_sink::WavSink;

use crate::error::SinkError;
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

    /// Writes interleaved samples, returns how many were accepted (may be
    /// fewer than `samples.len()` under back-pressure).
    fn write(&mut self, samples: &[f32]) -> Result<usize, SinkError>;

    /// Output latency: samples already handed to `write` but not yet audible.
    fn latency(&self) -> Duration;

    fn close(&mut self);
}
