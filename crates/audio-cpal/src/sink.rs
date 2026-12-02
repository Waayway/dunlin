use audio_engine::RateSet;
use audio_engine::SinkError;
use audio_engine::sink::AudioSink;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::time::Duration;

/// `cpal` output backed by an `rtrb` ring buffer: `write` is the producer
/// side (never blocks), the device callback is the consumer side and plays
/// silence on underrun rather than stalling or panicking.
pub struct CpalSink {
    device_name: Option<String>,
    stream: Option<cpal::Stream>,
    producer: Option<rtrb::Producer<f32>>,
    capacity: usize,
    sample_rate: u32,
    channels: u16,
}

impl CpalSink {
    /// Uses the host's default output device.
    pub fn new() -> Self {
        Self::with_device(None)
    }

    /// Selects a device by its display name; falls back to the default
    /// device if `name` is `None`.
    pub fn with_device(name: Option<String>) -> Self {
        Self {
            device_name: name,
            stream: None,
            producer: None,
            capacity: 0,
            sample_rate: 0,
            channels: 0,
        }
    }
}

impl Default for CpalSink {
    fn default() -> Self {
        Self::new()
    }
}

fn pick_device(name: Option<&str>) -> Result<cpal::Device, SinkError> {
    let host = cpal::default_host();
    match name {
        Some(name) => host
            .output_devices()
            .map_err(|e| SinkError::Device(e.to_string()))?
            .find(|d| d.to_string() == name)
            .ok_or(SinkError::NoDevice),
        None => host.default_output_device().ok_or(SinkError::NoDevice),
    }
}

impl AudioSink for CpalSink {
    /// The rate ranges the device (the chosen one, or the system default as it is right now)
    /// lists for `channels`. Asked afresh every time: on a Mac the default output moves
    /// between a speaker, a DAC and Bluetooth headphones, and they do not offer the same rates.
    fn supported_rates(&mut self, channels: u16) -> Option<RateSet> {
        let device = pick_device(self.device_name.as_deref()).ok()?;
        let configs = device.supported_output_configs().ok()?;
        RateSet::new(
            configs
                .filter(|config| config.channels() == channels)
                .map(|config| (config.min_sample_rate(), config.max_sample_rate())),
        )
    }

    /// Resolves the system default to its real name rather than reporting it as
    /// "default", so the output key a caller builds from this still means the same
    /// physical device after the default moves — see the trait's own doc comment.
    fn output_name(&self) -> Option<String> {
        pick_device(self.device_name.as_deref())
            .ok()
            .map(|device| device.to_string())
    }

    fn open(&mut self, sample_rate: u32, channels: u16) -> Result<(), SinkError> {
        let device = pick_device(self.device_name.as_deref())?;
        let config = cpal::StreamConfig {
            channels,
            sample_rate,
            buffer_size: cpal::BufferSize::Default,
        };

        // About half a second of read-ahead.
        let capacity = (sample_rate as usize * channels as usize / 2).max(channels as usize);
        let (producer, mut consumer) = rtrb::RingBuffer::<f32>::new(capacity);

        let stream = device
            .build_output_stream(
                config,
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    for sample in data.iter_mut() {
                        *sample = consumer.pop().unwrap_or(0.0);
                    }
                },
                |err| tracing::error!(error = %err, "cpal output stream error"),
                None,
            )
            .map_err(|e| SinkError::Device(e.to_string()))?;
        stream
            .play()
            .map_err(|e| SinkError::Device(e.to_string()))?;

        self.stream = Some(stream);
        self.producer = Some(producer);
        self.capacity = capacity;
        self.sample_rate = sample_rate;
        self.channels = channels;
        Ok(())
    }

    fn write(&mut self, samples: &[f32]) -> Result<usize, SinkError> {
        let producer = self
            .producer
            .as_mut()
            .ok_or_else(|| SinkError::Device("sink not open".to_string()))?;
        let mut written = 0;
        for &sample in samples {
            if producer.push(sample).is_err() {
                break; // ring buffer full: back-pressure, caller retries the rest.
            }
            written += 1;
        }
        Ok(written)
    }

    fn latency(&self) -> Duration {
        let Some(producer) = &self.producer else {
            return Duration::ZERO;
        };
        if self.sample_rate == 0 || self.channels == 0 {
            return Duration::ZERO;
        }
        let buffered_frames = (self.capacity - producer.slots()) / self.channels as usize;
        Duration::from_secs_f64(buffered_frames as f64 / self.sample_rate as f64)
    }

    fn close(&mut self) {
        if let Some(stream) = self.stream.take() {
            let _ = stream.pause();
        }
        self.producer = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_device_is_an_error_not_a_panic() {
        // This host has no real sound card. Enumeration may still return a
        // host-level virtual/default ALSA entry rather than an empty list
        // (observed on the agent host), so the only thing asserted here is
        // that enumeration itself never panics; selecting a made-up device
        // name must still fail gracefully below.
        let host = cpal::default_host();
        let _ = host.output_devices();

        let mut sink = CpalSink::with_device(Some("definitely-not-a-real-device".to_string()));
        let err = sink.open(44_100, 2).expect_err("no such device");
        assert!(matches!(err, SinkError::NoDevice));
    }

    #[test]
    fn output_name_is_none_for_a_device_that_does_not_exist_and_never_panics() {
        let sink = CpalSink::with_device(Some("definitely-not-a-real-device".to_string()));
        assert_eq!(sink.output_name(), None);
    }

    #[test]
    fn default_device_open_handles_absence_gracefully() {
        // No crash either way on a host with no default output device.
        let mut sink = CpalSink::new();
        match sink.open(44_100, 2) {
            Ok(()) => sink.close(),
            Err(SinkError::NoDevice) | Err(SinkError::Device(_)) => {}
            Err(SinkError::Io(_)) => panic!("unexpected io error opening a device"),
        }
    }
}
