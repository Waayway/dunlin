//! | `close(&mut self)` | `release() -> Result<(), SinkError>` || `latency(&self) -> Duration` | `latency_ms() -> Result<u32, SinkError>` || `close(&mut self)` | `release()` | infallible and idempotent on both sides. Renamed because UniFFI generates a `close()` of its own on every foreign-trait implementation and the Kotlin would not compile; `release()` is `AudioTrack`-s own word for it. |A foreign [`PcmSinkCallback`] as the engine's own [`AudioSink`].
//!
//! The mapping, method by method. `audio_engine::AudioSink` is the left column and it is
//! the one that cannot change: the engine's writer loop, its position reporting and its
//! gapless path are all written against it.
//!
//! | `AudioSink` | `PcmSinkCallback` | notes |
//! | --- | --- | --- |
//! | `open(&mut self, sample_rate: u32, channels: u16) -> Result<(), SinkError>` | `open(sample_rate, channels) -> Result<(), SinkError>` | same arguments, same order. `&mut self` becomes `&self` because the foreign object is shared (`Arc`) and does its own locking. |
//! | `write(&mut self, samples: &[f32]) -> Result<usize, SinkError>` | `write(samples: Vec<f32>) -> Result<u32, SinkError>` | the slice is copied into the `Vec` UniFFI lifts; `usize` ↔ `u32` because UniFFI has no `usize`. The returned count is **samples accepted**, clamped to what was offered. |
//! | `latency(&self) -> Duration` | `latency_ms() -> u32` | `Duration` is not a UniFFI type; milliseconds are what both `AudioTrack.getTimestamp` and a buffer-size calculation give you anyway. Converted with `Duration::from_millis`. |
//! | `close(&mut self)` | `close()` | infallible on both sides, and idempotent on both sides. |
//! | — | `SinkError::Callback` | no `AudioSink` counterpart: it is an unexpected foreign exception, mapped to `audio_engine::SinkError::Device` so the engine treats it like any other output failure. |
//!
//! What is deliberately absent: `pause`, `resume`, `flush`. See [`PcmSinkCallback`].

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use audio_engine::SinkError as EngineSinkError;
use audio_engine::sink::AudioSink;

use crate::sink_callback::{PcmSinkCallback, SinkError};
use crate::sink_stats::SinkStats;

/// Counters shared by every sink the engine builds from one callback, so the numbers
/// survive a reopen (and a device change) and a shell can show them.
///
/// Atomics rather than a lock: `write` touches two of them per audio buffer on the
/// playback thread, and nothing else may ever make that thread wait.
#[derive(Debug, Default)]
pub(crate) struct SinkCounters {
    opens: AtomicU64,
    samples_accepted: AtomicU64,
    short_writes: AtomicU64,
    errors: AtomicU64,
    last_error: std::sync::Mutex<Option<String>>,
}

impl SinkCounters {
    fn record_error(&self, error: &SinkError) {
        self.errors.fetch_add(1, Ordering::Relaxed);
        let message = error.to_string();
        match self.last_error.lock() {
            Ok(mut slot) => *slot = Some(message),
            Err(poisoned) => *poisoned.into_inner() = Some(message),
        }
    }

    pub(crate) fn snapshot(&self) -> SinkStats {
        SinkStats {
            opens: self.opens.load(Ordering::Relaxed),
            samples_accepted: self.samples_accepted.load(Ordering::Relaxed),
            short_writes: self.short_writes.load(Ordering::Relaxed),
            errors: self.errors.load(Ordering::Relaxed),
            last_error: match self.last_error.lock() {
                Ok(slot) => slot.clone(),
                Err(poisoned) => poisoned.into_inner().clone(),
            },
        }
    }
}

/// The engine's sink, implemented by Kotlin or Swift.
pub struct ForeignPcmSink {
    callback: Arc<dyn PcmSinkCallback>,
    counters: Arc<SinkCounters>,
}

impl ForeignPcmSink {
    /// Named `wrap` for the same reason as `ForeignSecretStore::wrap`: it is an adapter,
    /// not a type anything else should name.
    pub(crate) fn wrap(callback: Arc<dyn PcmSinkCallback>, counters: Arc<SinkCounters>) -> Self {
        Self { callback, counters }
    }

    /// The `sink_factory` closure `audio_engine::Engine` takes. The device name is
    /// ignored: a platform with a foreign sink has no enumerable devices (see
    /// `dunlin_core::NoDevices`) and routing is the system's business, not the app's.
    pub(crate) fn factory(
        callback: Arc<dyn PcmSinkCallback>,
        counters: Arc<SinkCounters>,
    ) -> impl Fn(Option<&str>) -> Box<dyn AudioSink> + Send + 'static {
        move |_device| {
            Box::new(Self::wrap(Arc::clone(&callback), Arc::clone(&counters))) as Box<dyn AudioSink>
        }
    }
}

impl AudioSink for ForeignPcmSink {
    fn open(&mut self, sample_rate: u32, channels: u16) -> Result<(), EngineSinkError> {
        match self.callback.open(sample_rate, channels) {
            Ok(()) => {
                self.counters.opens.fetch_add(1, Ordering::Relaxed);
                Ok(())
            }
            Err(error) => {
                self.counters.record_error(&error);
                Err(engine_error(error))
            }
        }
    }

    fn write(&mut self, samples: &[f32]) -> Result<usize, EngineSinkError> {
        match self.callback.write(samples.to_vec()) {
            Ok(accepted) => {
                // A foreign side claiming more than it was given would make the engine
                // skip audio it never played, so the count is clamped rather than trusted.
                let accepted = (accepted as usize).min(samples.len());
                if accepted < samples.len() {
                    self.counters.short_writes.fetch_add(1, Ordering::Relaxed);
                }
                self.counters
                    .samples_accepted
                    .fetch_add(accepted as u64, Ordering::Relaxed);
                Ok(accepted)
            }
            Err(error) => {
                self.counters.record_error(&error);
                Err(engine_error(error))
            }
        }
    }

    fn latency(&self) -> Duration {
        match self.callback.latency_ms() {
            Ok(ms) => Duration::from_millis(u64::from(ms)),
            Err(error) => {
                // `AudioSink::latency` cannot fail, and there is nothing useful to do with
                // a failure here in any case: zero means "the position is the frames I
                // have written", which is the honest answer when the sink will not say.
                self.counters.record_error(&error);
                Duration::ZERO
            }
        }
    }

    fn close(&mut self) {
        if let Err(error) = self.callback.release() {
            self.counters.record_error(&error);
        }
    }
}

/// A foreign failure as the engine's own error. `Callback` folds into `Device`: to the
/// engine an exception from the output and a refusal from the output are the same event —
/// stop, report, stay usable.
fn engine_error(error: SinkError) -> EngineSinkError {
    match error {
        SinkError::NoDevice { .. } => EngineSinkError::NoDevice,
        SinkError::Device { message } | SinkError::Callback { message } => {
            EngineSinkError::Device(message)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// A foreign sink that does whatever a test tells it to.
    struct Fake {
        accept: usize,
        error: Option<SinkError>,
        written: Mutex<Vec<f32>>,
        closes: AtomicU64,
    }

    impl Fake {
        fn accepting(accept: usize) -> Arc<Self> {
            Arc::new(Self {
                accept,
                error: None,
                written: Mutex::new(Vec::new()),
                closes: AtomicU64::new(0),
            })
        }

        fn failing(error: SinkError) -> Arc<Self> {
            Arc::new(Self {
                accept: 0,
                error: Some(error),
                written: Mutex::new(Vec::new()),
                closes: AtomicU64::new(0),
            })
        }
    }

    impl PcmSinkCallback for Fake {
        fn open(&self, _sample_rate: u32, _channels: u16) -> Result<(), SinkError> {
            match &self.error {
                Some(error) => Err(error.clone()),
                None => Ok(()),
            }
        }

        fn write(&self, samples: Vec<f32>) -> Result<u32, SinkError> {
            if let Some(error) = &self.error {
                return Err(error.clone());
            }
            let accepted = self.accept.min(samples.len());
            self.written
                .lock()
                .expect("the test lock")
                .extend_from_slice(&samples[..accepted]);
            Ok(accepted as u32)
        }

        fn latency_ms(&self) -> Result<u32, SinkError> {
            Ok(17)
        }

        fn release(&self) -> Result<(), SinkError> {
            self.closes.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }
    }

    fn sink(fake: Arc<Fake>) -> (ForeignPcmSink, Arc<SinkCounters>) {
        let counters = Arc::new(SinkCounters::default());
        (ForeignPcmSink::wrap(fake, Arc::clone(&counters)), counters)
    }

    #[test]
    fn a_full_write_is_passed_through_and_counted() {
        let fake = Fake::accepting(4);
        let (mut sink, counters) = sink(Arc::clone(&fake));
        assert!(sink.open(48_000, 2).is_ok());
        assert_eq!(sink.write(&[0.1, 0.2, 0.3, 0.4]).expect("accepted"), 4);
        assert_eq!(
            *fake.written.lock().expect("the test lock"),
            vec![0.1, 0.2, 0.3, 0.4]
        );
        let stats = counters.snapshot();
        assert_eq!(stats.opens, 1);
        assert_eq!(stats.samples_accepted, 4);
        assert_eq!(stats.short_writes, 0);
        assert_eq!(stats.errors, 0);
    }

    /// A short write is back-pressure, not a failure: the engine retries the remainder.
    #[test]
    fn a_short_write_is_reported_as_back_pressure_and_not_as_an_error() {
        let (mut sink, counters) = sink(Fake::accepting(2));
        assert_eq!(sink.write(&[0.0; 6]).expect("accepted"), 2);
        let stats = counters.snapshot();
        assert_eq!(stats.short_writes, 1);
        assert_eq!(stats.errors, 0);
    }

    /// The clamp. A foreign side that over-reports must not make the engine believe audio
    /// it never played has been played.
    #[test]
    fn a_count_larger_than_the_buffer_is_clamped() {
        let (mut sink, _) = sink(Fake::accepting(1_000));
        assert_eq!(sink.write(&[0.0; 3]).expect("accepted"), 3);
    }

    /// The case that must not panic: an exception on the foreign side arrives as
    /// `SinkError::Callback` (that is what UniFFI's generated scaffolding produces once
    /// `From<UnexpectedUniFFICallbackError>` exists) and comes out as an ordinary engine
    /// error, with the message kept for diagnostics.
    #[test]
    fn an_unexpected_foreign_exception_becomes_a_typed_error_and_is_counted() {
        let unexpected = SinkError::from(uniffi::UnexpectedUniFFICallbackError::new(
            "java.lang.IllegalStateException: AudioTrack is uninitialized",
        ));
        let (mut sink, counters) = sink(Fake::failing(unexpected));
        let error = sink.write(&[0.0; 8]).expect_err("the write must fail");
        assert!(
            matches!(error, EngineSinkError::Device(ref message) if message.contains("AudioTrack is uninitialized")),
            "unexpected error: {error:?}"
        );
        let stats = counters.snapshot();
        assert_eq!(stats.errors, 1);
        assert!(
            stats
                .last_error
                .unwrap_or_default()
                .contains("the audio output failed"),
            "the diagnostics line does not say the output failed"
        );
    }

    #[test]
    fn no_device_keeps_its_own_variant_so_the_engine_can_tell_them_apart() {
        let (mut sink, _) = sink(Fake::failing(SinkError::NoDevice {
            message: "no AudioTrack".to_string(),
        }));
        assert!(matches!(
            sink.open(44_100, 2),
            Err(EngineSinkError::NoDevice)
        ));
    }

    #[test]
    fn latency_is_milliseconds_and_close_reaches_the_foreign_side() {
        let fake = Fake::accepting(0);
        let (mut sink, _) = sink(Arc::clone(&fake));
        assert_eq!(sink.latency(), Duration::from_millis(17));
        sink.close();
        sink.close();
        assert_eq!(fake.closes.load(Ordering::Relaxed), 2);
    }

    /// Every sink the factory builds shares one set of counters, so a reopen (or a format
    /// change mid-queue) does not reset what Diagnostics shows.
    #[test]
    fn sinks_from_one_factory_share_their_counters() {
        let counters = Arc::new(SinkCounters::default());
        let factory = ForeignPcmSink::factory(Fake::accepting(2), Arc::clone(&counters));
        let mut first = factory(None);
        let mut second = factory(Some("ignored"));
        assert_eq!(first.write(&[0.0; 2]).expect("accepted"), 2);
        assert_eq!(second.write(&[0.0; 2]).expect("accepted"), 2);
        assert_eq!(counters.snapshot().samples_accepted, 4);
    }
}
