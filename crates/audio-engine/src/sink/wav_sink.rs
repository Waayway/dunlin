use super::AudioSink;
use crate::error::SinkError;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

/// Writes a 16-bit PCM WAV file. Buffers in memory and writes the file (with
/// a correctly-sized header) on `close`, so it is only suitable for the
/// short fixtures used by tests.
pub struct WavSink {
    path: PathBuf,
    sample_rate: u32,
    channels: u16,
    samples: Vec<i16>,
}

impl WavSink {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            sample_rate: 0,
            channels: 0,
            samples: Vec::new(),
        }
    }

    fn write_file(&self) -> std::io::Result<()> {
        let data_len = self.samples.len() * 2;
        let byte_rate = self.sample_rate * self.channels as u32 * 2;
        let block_align = self.channels * 2;

        let mut file = std::fs::File::create(&self.path)?;
        file.write_all(b"RIFF")?;
        file.write_all(&((36 + data_len) as u32).to_le_bytes())?;
        file.write_all(b"WAVE")?;
        file.write_all(b"fmt ")?;
        file.write_all(&16u32.to_le_bytes())?;
        file.write_all(&1u16.to_le_bytes())?; // PCM
        file.write_all(&self.channels.to_le_bytes())?;
        file.write_all(&self.sample_rate.to_le_bytes())?;
        file.write_all(&byte_rate.to_le_bytes())?;
        file.write_all(&block_align.to_le_bytes())?;
        file.write_all(&16u16.to_le_bytes())?; // bits per sample
        file.write_all(b"data")?;
        file.write_all(&(data_len as u32).to_le_bytes())?;
        for sample in &self.samples {
            file.write_all(&sample.to_le_bytes())?;
        }
        Ok(())
    }
}

impl AudioSink for WavSink {
    fn open(&mut self, sample_rate: u32, channels: u16) -> Result<(), SinkError> {
        self.sample_rate = sample_rate;
        self.channels = channels;
        self.samples.clear();
        Ok(())
    }

    fn write(&mut self, samples: &[f32]) -> Result<usize, SinkError> {
        self.samples.extend(
            samples
                .iter()
                .map(|s| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16),
        );
        Ok(samples.len())
    }

    fn latency(&self) -> Duration {
        Duration::ZERO
    }

    fn close(&mut self) {
        if let Err(e) = self.write_file() {
            tracing::error!(path = %self.path.display(), error = %e, "failed to write WAV file");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decoder::Decoder;
    use crate::source::FileSource;

    #[test]
    fn round_trips_samples_within_quantization_tolerance() {
        let dir =
            std::env::temp_dir().join(format!("audio-engine-wav-sink-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("out.wav");

        let input: Vec<f32> = (0..200)
            .map(|i| ((i as f32) / 200.0 * 2.0 - 1.0) * 0.5)
            .collect();
        let mut sink = WavSink::new(&path);
        sink.open(44_100, 1).unwrap();
        sink.write(&input).unwrap();
        sink.close();

        let mut decoder = Decoder::new(Box::new(FileSource::open(&path).unwrap())).unwrap();
        let mut decoded = Vec::new();
        while let Some(buf) = decoder.next_packet().unwrap() {
            decoded.extend(buf.samples);
        }

        assert_eq!(decoded.len(), input.len());
        // One quantization step (1/32767) plus a little slack for the
        // decode side's own int16->f32 scale (symphonia divides by 32768).
        let tolerance = 2.0 / i16::MAX as f32;
        for (a, b) in input.iter().zip(decoded.iter()) {
            assert!((a - b).abs() < tolerance, "{a} vs {b}");
        }

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
