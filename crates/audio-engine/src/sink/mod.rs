mod cpal_sink;
mod null_sink;
mod wav_sink;

pub use cpal_sink::CpalSink;
pub use null_sink::NullSink;
pub use wav_sink::WavSink;

use crate::error::SinkError;
use std::time::Duration;

/// An audio output. `write` applies back-pressure by returning the number of
/// samples actually accepted; the caller retries the remainder.
///
/// Not `Send`: a sink (in particular `CpalSink`, whose platform stream
/// handle is not always `Send`) is created and lives entirely on the
/// `Engine`'s dedicated playback thread via its `sink_factory` closure,
/// which is `Send` and crosses threads instead.
pub trait AudioSink {
    fn open(&mut self, sample_rate: u32, channels: u16) -> Result<(), SinkError>;

    /// Writes interleaved samples, returns how many were accepted (may be
    /// fewer than `samples.len()` under back-pressure).
    fn write(&mut self, samples: &[f32]) -> Result<usize, SinkError>;

    /// Output latency: samples already handed to `write` but not yet audible.
    fn latency(&self) -> Duration;

    fn close(&mut self);
}

/// The display names of every output device the default host offers, in the host's own
/// order, de-duplicated. Never panics and never fails: a machine with no sound card (the
/// agent host, a headless CI box) simply has no devices, which is a legitimate answer.
///
/// Returned as plain `String`s so nothing above this crate has to name a `cpal` type —
/// `playback` wraps this in `app_core::AudioDevices` for the settings page.
pub fn output_device_names() -> Vec<String> {
    use cpal::traits::HostTrait;

    let Ok(devices) = cpal::default_host().output_devices() else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for device in devices {
        let name = device.to_string();
        if !name.is_empty() && !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enumerating_devices_never_panics_and_never_repeats_a_name() {
        // This host has no real sound card; ALSA may still report a virtual entry.
        let names = output_device_names();
        let mut sorted = names.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), names.len());
        assert!(names.iter().all(|name| !name.is_empty()));
    }
}
