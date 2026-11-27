use crate::decoder::AudioBuffer;
use crate::error::AudioError;
use rubato::{
    Resampler as _, SincFixedIn, SincInterpolationParameters, SincInterpolationType, WindowFunction,
};

const CHUNK_SIZE: usize = 1024;

struct Inner {
    resampler: SincFixedIn<f32>,
    pending: Vec<Vec<f32>>,
    scratch: Vec<Vec<f32>>,
}

/// Converts interleaved `f32` audio between sample rates with rubato's
/// sinc interpolator (quality preset: `sinc_len=256`, `oversampling=256`,
/// linear interpolation, Blackman-Harris window - rubato's own documented
/// "good quality" example settings). A no-op when the rates already match.
/// Buffers partial chunks internally since decoder packets rarely line up
/// with rubato's fixed input chunk size.
pub struct Resampler {
    inner: Option<Inner>,
    channels: u16,
    out_rate: u32,
}

impl Resampler {
    pub fn new(in_rate: u32, out_rate: u32, channels: u16) -> Result<Self, AudioError> {
        if in_rate == out_rate || channels == 0 {
            return Ok(Self {
                inner: None,
                channels,
                out_rate,
            });
        }

        let params = SincInterpolationParameters {
            sinc_len: 256,
            f_cutoff: 0.95,
            interpolation: SincInterpolationType::Linear,
            oversampling_factor: 256,
            window: WindowFunction::BlackmanHarris2,
        };
        let ratio = out_rate as f64 / in_rate as f64;
        let resampler = SincFixedIn::<f32>::new(ratio, 2.0, params, CHUNK_SIZE, channels as usize)
            .map_err(|e| AudioError::Resample(e.to_string()))?;
        let scratch = resampler.output_buffer_allocate(true);
        let pending = vec![Vec::new(); channels as usize];

        Ok(Self {
            inner: Some(Inner {
                resampler,
                pending,
                scratch,
            }),
            channels,
            out_rate,
        })
    }

    /// Resamples as many full chunks as `input` (plus anything buffered
    /// from a previous call) allows; leftover frames stay buffered.
    pub fn process(&mut self, input: &AudioBuffer) -> Result<AudioBuffer, AudioError> {
        let Some(inner) = &mut self.inner else {
            return Ok(input.clone());
        };

        let channels = self.channels as usize;
        for frame in input.samples.chunks(channels) {
            for (channel, &sample) in frame.iter().enumerate() {
                inner.pending[channel].push(sample);
            }
        }

        let mut out_samples = Vec::new();
        while inner.pending[0].len() >= CHUNK_SIZE {
            let in_chunks: Vec<&[f32]> = inner.pending.iter().map(|v| &v[..CHUNK_SIZE]).collect();
            let (_, out_len) = inner
                .resampler
                .process_into_buffer(&in_chunks, &mut inner.scratch, None)
                .map_err(|e| AudioError::Resample(e.to_string()))?;
            interleave_into(&inner.scratch, out_len, &mut out_samples);
            for channel in inner.pending.iter_mut() {
                channel.drain(..CHUNK_SIZE);
            }
        }

        Ok(AudioBuffer {
            samples: out_samples,
            channels: self.channels,
            sample_rate: self.out_rate,
        })
    }

    /// Pads any buffered partial chunk with silence and drains the
    /// resampler's internal filter delay, so the stream's final samples are
    /// not lost. Call once at end of stream.
    pub fn flush(&mut self) -> Result<AudioBuffer, AudioError> {
        let Some(inner) = &mut self.inner else {
            return Ok(AudioBuffer {
                samples: Vec::new(),
                channels: self.channels,
                sample_rate: self.out_rate,
            });
        };

        let mut out_samples = Vec::new();
        if inner.pending[0].is_empty() {
            let (_, out_len) = inner
                .resampler
                .process_partial_into_buffer::<Vec<f32>, _>(None, &mut inner.scratch, None)
                .map_err(|e| AudioError::Resample(e.to_string()))?;
            interleave_into(&inner.scratch, out_len, &mut out_samples);
        } else {
            let in_chunks: Vec<&[f32]> = inner.pending.iter().map(|v| v.as_slice()).collect();
            let (_, out_len) = inner
                .resampler
                .process_partial_into_buffer(Some(&in_chunks), &mut inner.scratch, None)
                .map_err(|e| AudioError::Resample(e.to_string()))?;
            interleave_into(&inner.scratch, out_len, &mut out_samples);
            for channel in inner.pending.iter_mut() {
                channel.clear();
            }
        }

        Ok(AudioBuffer {
            samples: out_samples,
            channels: self.channels,
            sample_rate: self.out_rate,
        })
    }
}

fn interleave_into(planar: &[Vec<f32>], frames: usize, out: &mut Vec<f32>) {
    out.reserve(frames * planar.len());
    for frame in 0..frames {
        for channel in planar {
            out.push(channel[frame]);
        }
    }
}

#[cfg(test)]
mod tests;
