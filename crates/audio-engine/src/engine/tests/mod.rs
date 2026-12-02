mod basic;
mod crossfade;
mod dash;
mod device_rates;
mod equalizer;
mod gapless;
mod loudness;
mod output_changed;
mod speed;
mod transport;

use super::*;
use crate::decoder::Decoder;
use crate::error::SinkError;
use crate::sink::{AudioSink, WavSink};
use crate::source::{AudioSource, FileSource};
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

/// `Command` holds a `Box<dyn AudioSource>` and so cannot derive `Debug`;
/// this avoids every call site needing `.unwrap()`'s `Debug` bound.
pub(super) fn send(engine: &Engine, command: Command) {
    assert!(
        engine.send(command).is_ok(),
        "engine thread exited unexpectedly"
    );
}

pub(super) fn fixture_path(name: &str) -> String {
    format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

pub(super) fn decode_fully(path: &str) -> (Vec<f32>, u16, u32) {
    let mut decoder = Decoder::new(Box::new(FileSource::open(path).unwrap())).unwrap();
    let format = decoder.format();
    let mut samples = Vec::new();
    while let Some(buf) = decoder.next_packet().unwrap() {
        samples.extend(buf.samples);
    }
    (samples, format.channels, format.sample_rate)
}

pub(super) fn wait_for(
    events: &EngineEvents,
    timeout: Duration,
    mut matches: impl FnMut(&EngineEvent) -> bool,
) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return false;
        }
        match events.recv_timeout(remaining.min(Duration::from_millis(100))) {
            Ok(event) if matches(&event) => return true,
            Ok(_) => continue,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => return false,
        }
    }
}

/// Records every sample it is handed, in order, behind a shared `Arc` so a
/// test can inspect it after the fact (the sink itself lives entirely on
/// the playback thread, same as `NullSink`/`WavSink`).
#[derive(Clone, Default)]
pub(super) struct CapturingSink {
    shared: Arc<Mutex<Vec<f32>>>,
}

impl CapturingSink {
    pub(super) fn shared(&self) -> Arc<Mutex<Vec<f32>>> {
        Arc::clone(&self.shared)
    }
}

impl AudioSink for CapturingSink {
    fn open(&mut self, _sample_rate: u32, _channels: u16) -> Result<(), SinkError> {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        Ok(())
    }

    fn write(&mut self, samples: &[f32]) -> Result<usize, SinkError> {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .extend_from_slice(samples);
        Ok(samples.len())
    }

    fn latency(&self) -> Duration {
        Duration::ZERO
    }

    fn close(&mut self) {}
}

pub(super) struct FailingSource;

impl Read for FailingSource {
    fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("simulated read failure"))
    }
}

impl Seek for FailingSource {
    fn seek(&mut self, _pos: SeekFrom) -> io::Result<u64> {
        Ok(0)
    }
}

impl AudioSource for FailingSource {
    fn byte_len(&self) -> Option<u64> {
        None
    }

    fn is_seekable(&self) -> bool {
        false
    }
}

pub(super) fn write_sine_wav(
    path: &std::path::Path,
    seconds: f32,
    sample_rate: u32,
    frequency: f32,
) {
    let frames = (seconds * sample_rate as f32) as usize;
    let samples: Vec<f32> = (0..frames)
        .map(|i| (std::f32::consts::TAU * frequency * i as f32 / sample_rate as f32).sin() * 0.5)
        .collect();
    let mut sink = WavSink::new(path);
    sink.open(sample_rate, 1).unwrap();
    sink.write(&samples).unwrap();
    sink.close();
}
