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
/// "good quality" example settings). A no-op when the rates already match
/// and the speed is 1.0.
/// Buffers partial chunks internally since decoder packets rarely line up
/// with rubato's fixed input chunk size.
///
/// This is also where **playback speed** happens, and the reason it is free: a track
/// played at `speed` is one whose frames are consumed `speed` times as fast, i.e. one
/// resampled as if the decoder's rate were `in_rate * speed`. Fewer output frames come
/// out for the same input (at 2x, half as many), so the track takes half the wall-clock
/// time — and every frequency in it is doubled, which is the pitch rising with the speed
/// that [`crate::engine::Command::SetSpeed`] promises.
pub struct Resampler {
    inner: Option<Inner>,
    channels: u16,
    in_rate: u32,
    out_rate: u32,
    speed: f32,
}

impl Resampler {
    pub fn new(in_rate: u32, out_rate: u32, channels: u16) -> Result<Self, AudioError> {
        Self::with_speed(in_rate, out_rate, channels, 1.0)
    }

    /// As [`Resampler::new`], but consuming the input `speed` times as fast. `speed` is
    /// clamped to the engine's own range, so a zero or a NaN can never become a ratio.
    pub fn with_speed(
        in_rate: u32,
        out_rate: u32,
        channels: u16,
        speed: f32,
    ) -> Result<Self, AudioError> {
        let speed = crate::speed::clamp_speed(speed);
        let mut resampler = Self {
            inner: None,
            channels,
            in_rate,
            out_rate,
            speed,
        };
        resampler.rebuild()?;
        Ok(resampler)
    }

    /// Changes the speed of a resampler that is already running, carrying over whatever
    /// frames it had buffered (except on the way back to the bypass, which has nowhere to
    /// keep them). The filter itself is rebuilt rather than rubato's ratio being ramped:
    /// 0.5 to 2.0 sits exactly on the edge of the factor-of-two window a `SincFixedIn`
    /// built for one ratio will accept, and a rebuild has no edge case at the ends of the
    /// range. The cost is the filter's own delay (128 frames, under 3 ms) being dropped at
    /// the moment of the change — a soft click, which is why this is a transport control
    /// the listener operates and not something applied on a timer.
    pub fn set_speed(&mut self, speed: f32) -> Result<(), AudioError> {
        let speed = crate::speed::clamp_speed(speed);
        if (speed - self.speed).abs() < f32::EPSILON {
            return Ok(());
        }
        self.speed = speed;
        let buffered = self.inner.take().map(|inner| inner.pending);
        self.rebuild()?;
        if let (Some(inner), Some(buffered)) = (self.inner.as_mut(), buffered) {
            inner.pending = buffered;
        }
        Ok(())
    }

    /// The speed-adjusted input rate: what the resampler pretends the decoder's rate is.
    fn effective_in_rate(&self) -> f64 {
        self.in_rate as f64 * self.speed as f64
    }

    /// Builds (or rebuilds) the filter for the current rates and speed, leaving `inner`
    /// `None` for the bypass case — matching rates at normal speed, where the samples
    /// pass through untouched and bit-exact.
    fn rebuild(&mut self) -> Result<(), AudioError> {
        self.inner = None;
        let bypass = self.channels == 0
            || (self.in_rate == self.out_rate && (self.speed - 1.0).abs() < f32::EPSILON);
        if bypass {
            return Ok(());
        }

        let params = SincInterpolationParameters {
            sinc_len: 256,
            f_cutoff: 0.95,
            interpolation: SincInterpolationType::Linear,
            oversampling_factor: 256,
            window: WindowFunction::BlackmanHarris2,
        };
        let ratio = self.out_rate as f64 / self.effective_in_rate();
        let resampler =
            SincFixedIn::<f32>::new(ratio, 2.0, params, CHUNK_SIZE, self.channels as usize)
                .map_err(|e| AudioError::Resample(e.to_string()))?;
        let scratch = resampler.output_buffer_allocate(true);
        let pending = vec![Vec::new(); self.channels as usize];

        self.inner = Some(Inner {
            resampler,
            pending,
            scratch,
        });
        Ok(())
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
