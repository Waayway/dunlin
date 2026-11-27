use std::time::Duration;

/// A decoded packet as interleaved `f32` samples. `f32`'s 24-bit mantissa
/// represents 24-bit PCM (hi-res lossless) exactly, so no precision is lost
/// converting from the source bit depth.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AudioBuffer {
    pub samples: Vec<f32>,
    pub channels: u16,
    pub sample_rate: u32,
}

impl AudioBuffer {
    pub fn frames(&self) -> usize {
        if self.channels == 0 {
            0
        } else {
            self.samples.len() / self.channels as usize
        }
    }
}

/// The decoded stream's format, known after opening (duration only if the
/// container states a frame count).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackFormat {
    pub sample_rate: u32,
    pub channels: u16,
    pub bits_per_sample: Option<u32>,
    pub duration: Option<Duration>,
}
