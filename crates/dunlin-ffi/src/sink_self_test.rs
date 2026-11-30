use std::sync::Arc;
use std::time::Instant;

use audio_engine::sink::AudioSink;

use crate::foreign_sink::{ForeignPcmSink, SinkCounters};
use crate::sink_callback::PcmSinkCallback;
use crate::sink_stats::SinkStats;

/// One second is plenty to hear and plenty to measure; anything longer would be a shell
/// blocking a thread on a self-test.
const MAX_FRAMES: u32 = 192_000;
/// A quiet tone. Loud enough to be audible on a phone, far enough below full scale that a
/// mis-scaled implementation (16-bit integers read as floats, say) is obvious rather than
/// painful.
const AMPLITUDE: f32 = 0.2;
const TONE_HZ: f32 = 440.0;

/// Drives a [`PcmSinkCallback`] through a whole short playback — open, a tone, latency,
/// close — and reports what happened.
///
/// This exists because of a gap no test can close: the real sink only ever runs on the
/// owner's phone. The build host has no Android, no audio device and no TIDAL account, so
/// "does this `AudioTrack` implementation work?" cannot be answered here. A shell can put
/// this behind a button in its diagnostics screen and get the answer in one tap, with no
/// login, no network and no queue — which separates "audio is broken" from "TIDAL is
/// broken" on a device nobody can attach a debugger to.
///
/// It goes through exactly the adapter the engine uses ([`ForeignPcmSink`]), including the
/// retry-on-short-write loop, so a sink that passes this has satisfied the contract the
/// engine will hold it to. What it does *not* exercise: a format change mid-queue, a
/// sustained hour of writes, and audio focus.
///
/// Returns the counters rather than throwing, because a failure *is* the answer: look at
/// `errors` and `last_error`.
#[uniffi::export]
pub fn check_pcm_sink(
    sink: Arc<dyn PcmSinkCallback>,
    sample_rate: u32,
    channels: u16,
    frames: u32,
) -> SinkStats {
    let counters = Arc::new(SinkCounters::default());
    let mut adapter = ForeignPcmSink::wrap(sink, Arc::clone(&counters));
    let channels = channels.max(1);
    let sample_rate = sample_rate.max(8_000);
    let frames = frames.min(MAX_FRAMES);

    if adapter.open(sample_rate, channels).is_err() {
        return counters.snapshot();
    }
    let samples = tone(sample_rate, channels, frames);
    // The engine's own writer loop, in miniature: a short write is back-pressure and the
    // remainder is retried. Bounded by a deadline so a sink that always accepts nothing
    // cannot spin for ever.
    let deadline = Instant::now() + std::time::Duration::from_secs(5);
    let mut offset = 0;
    while offset < samples.len() && Instant::now() < deadline {
        match adapter.write(&samples[offset..]) {
            Ok(0) => std::thread::sleep(std::time::Duration::from_millis(2)),
            Ok(accepted) => offset += accepted,
            Err(_) => break,
        }
    }
    let _ = adapter.latency();
    adapter.close();
    counters.snapshot()
}

/// An interleaved sine, the same in every channel.
fn tone(sample_rate: u32, channels: u16, frames: u32) -> Vec<f32> {
    let step = std::f32::consts::TAU * TONE_HZ / sample_rate as f32;
    let mut samples = Vec::with_capacity(frames as usize * channels as usize);
    for frame in 0..frames {
        let value = (step * frame as f32).sin() * AMPLITUDE;
        for _ in 0..channels {
            samples.push(value);
        }
    }
    samples
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sink_callback::SinkError;
    use std::sync::Mutex;

    /// A sink that only ever takes a few samples at a time, like an `AudioTrack` with a
    /// small buffer and a non-blocking write.
    struct Trickle {
        received: Mutex<usize>,
        opened: Mutex<Option<(u32, u16)>>,
        closed: Mutex<bool>,
    }

    impl PcmSinkCallback for Trickle {
        fn open(&self, sample_rate: u32, channels: u16) -> Result<(), SinkError> {
            *self.opened.lock().expect("the test lock") = Some((sample_rate, channels));
            Ok(())
        }

        fn write(&self, samples: Vec<f32>) -> Result<u32, SinkError> {
            let accepted = samples.len().min(64);
            *self.received.lock().expect("the test lock") += accepted;
            Ok(accepted as u32)
        }

        fn latency_ms(&self) -> Result<u32, SinkError> {
            Ok(3)
        }

        fn release(&self) -> Result<(), SinkError> {
            *self.closed.lock().expect("the test lock") = true;
            Ok(())
        }
    }

    #[test]
    fn the_self_test_opens_writes_every_sample_and_closes() {
        let sink = Arc::new(Trickle {
            received: Mutex::new(0),
            opened: Mutex::new(None),
            closed: Mutex::new(false),
        });
        let stats = check_pcm_sink(
            Arc::clone(&sink) as Arc<dyn PcmSinkCallback>,
            48_000,
            2,
            1_000,
        );
        assert_eq!(
            *sink.opened.lock().expect("the test lock"),
            Some((48_000, 2))
        );
        assert!(*sink.closed.lock().expect("the test lock"));
        assert_eq!(*sink.received.lock().expect("the test lock"), 2_000);
        assert_eq!(stats.opens, 1);
        assert_eq!(stats.samples_accepted, 2_000);
        assert!(
            stats.short_writes > 0,
            "a trickling sink must show back-pressure"
        );
        assert_eq!(stats.errors, 0);
    }

    /// A sink that refuses to open is reported, not retried and not panicked on.
    #[test]
    fn a_sink_that_will_not_open_is_reported() {
        struct Refusing;

        impl PcmSinkCallback for Refusing {
            fn open(&self, _sample_rate: u32, _channels: u16) -> Result<(), SinkError> {
                Err(SinkError::NoDevice {
                    message: "no AudioTrack could be constructed".to_string(),
                })
            }

            fn write(&self, _samples: Vec<f32>) -> Result<u32, SinkError> {
                unreachable!("nothing may be written to a sink that did not open")
            }

            fn latency_ms(&self) -> Result<u32, SinkError> {
                Ok(0)
            }

            fn release(&self) -> Result<(), SinkError> {
                Ok(())
            }
        }

        let stats = check_pcm_sink(Arc::new(Refusing), 44_100, 2, 100);
        assert_eq!(stats.opens, 0);
        assert_eq!(stats.samples_accepted, 0);
        assert_eq!(stats.errors, 1);
        assert!(
            stats
                .last_error
                .unwrap_or_default()
                .contains("no AudioTrack could be constructed")
        );
    }

    /// The frame count is clamped, so a shell cannot ask for an hour of tone and block a
    /// thread; and a zero-channel request is corrected rather than dividing by zero.
    #[test]
    fn the_request_is_clamped_to_something_sane() {
        struct Accepting;

        impl PcmSinkCallback for Accepting {
            fn open(&self, _sample_rate: u32, _channels: u16) -> Result<(), SinkError> {
                Ok(())
            }

            fn write(&self, samples: Vec<f32>) -> Result<u32, SinkError> {
                Ok(samples.len() as u32)
            }

            fn latency_ms(&self) -> Result<u32, SinkError> {
                Ok(0)
            }

            fn release(&self) -> Result<(), SinkError> {
                Ok(())
            }
        }

        let stats = check_pcm_sink(Arc::new(Accepting), 0, 0, u32::MAX);
        assert_eq!(stats.samples_accepted, u64::from(MAX_FRAMES));
    }
}
