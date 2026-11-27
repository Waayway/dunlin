use super::AudioSink;
use crate::error::SinkError;
use std::time::Duration;

/// Discards everything written; counts samples for assertions in tests.
#[derive(Default)]
pub struct NullSink {
    sample_rate: u32,
    channels: u16,
    samples_written: u64,
}

impl NullSink {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn samples_written(&self) -> u64 {
        self.samples_written
    }
}

impl AudioSink for NullSink {
    fn open(&mut self, sample_rate: u32, channels: u16) -> Result<(), SinkError> {
        self.sample_rate = sample_rate;
        self.channels = channels;
        Ok(())
    }

    fn write(&mut self, samples: &[f32]) -> Result<usize, SinkError> {
        self.samples_written += samples.len() as u64;
        Ok(samples.len())
    }

    fn latency(&self) -> Duration {
        Duration::ZERO
    }

    fn close(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_written_samples() {
        let mut sink = NullSink::new();
        sink.open(44_100, 2).unwrap();
        assert_eq!(sink.write(&[0.0; 10]).unwrap(), 10);
        assert_eq!(sink.samples_written(), 10);
    }
}
