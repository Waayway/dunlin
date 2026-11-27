use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use app_core::{
    BoxFuture, CoreError, Quality, QualityPreference, ResolvedStream, StreamResolver, StreamSource,
    TrackId,
};

/// Serves a short generated sine-tone WAV per `resolve` call, so `--fake` mode (and this
/// crate's own tests) never need a real TIDAL stream or network access. Bytes stay
/// in-memory — handed out through a `fake-wav:<id>` handle rather than a `data:` URI, kept
/// in a small id -> bytes table (`take_bytes` is this fake's own round-trip check; nothing
/// downstream is expected to understand the `fake-wav:` scheme).
#[derive(Default)]
pub struct FakeStreamResolver {
    next_id: AtomicU64,
    streams: Mutex<HashMap<u64, Vec<u8>>>,
}

const SCHEME: &str = "fake-wav:";
const SAMPLE_RATE: u32 = 44_100;
const DURATION_SECS: f32 = 1.0;
const FREQUENCY_HZ: f32 = 440.0;

impl FakeStreamResolver {
    pub fn new() -> Self {
        Self::default()
    }

    /// Looks up the bytes behind a `fake-wav:<id>` handle this resolver produced earlier.
    pub fn take_bytes(&self, url: &str) -> Option<Vec<u8>> {
        let id: u64 = url.strip_prefix(SCHEME)?.parse().ok()?;
        self.streams
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&id)
    }

    fn register(&self, bytes: Vec<u8>) -> String {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.streams
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id, bytes);
        format!("{SCHEME}{id}")
    }
}

impl StreamResolver for FakeStreamResolver {
    fn resolve(
        &self,
        _track: TrackId,
        preference: QualityPreference,
    ) -> BoxFuture<'_, Result<ResolvedStream, CoreError>> {
        Box::pin(async move {
            let bytes = sine_wav(SAMPLE_RATE, DURATION_SECS, FREQUENCY_HZ);
            let url = self.register(bytes);
            let quality = match preference {
                QualityPreference::Max | QualityPreference::Lossless => Quality::Lossless,
                QualityPreference::High => Quality::High,
                QualityPreference::Low => Quality::Normal,
            };
            Ok(ResolvedStream {
                source: StreamSource::Url(url),
                quality,
                codec: "pcm_s16le".to_string(),
                sample_rate: Some(SAMPLE_RATE),
                bit_depth: Some(16),
                replay_gain: None,
            })
        })
    }
}

/// A minimal 16-bit PCM mono WAV: just enough for a fake stream to round-trip through
/// this resolver's own test below, with no dependency on `audio-engine`.
fn sine_wav(sample_rate: u32, duration_secs: f32, frequency_hz: f32) -> Vec<u8> {
    let frame_count = (sample_rate as f32 * duration_secs) as u32;
    let samples: Vec<i16> = (0..frame_count)
        .map(|i| {
            let t = i as f32 / sample_rate as f32;
            let value = (2.0 * std::f32::consts::PI * frequency_hz * t).sin();
            (value * i16::MAX as f32 * 0.8) as i16
        })
        .collect();

    let data_len = samples.len() * 2;
    let byte_rate = sample_rate * 2;
    let mut wav = Vec::with_capacity(44 + data_len);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes()); // block align
    wav.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(data_len as u32).to_le_bytes());
    for sample in samples {
        wav.extend_from_slice(&sample.to_le_bytes());
    }
    wav
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_returns_a_fake_wav_handle_and_metadata() {
        let resolver = FakeStreamResolver::new();
        let resolved =
            pollster::block_on(resolver.resolve(TrackId::new("t1"), QualityPreference::Max))
                .unwrap();
        assert_eq!(resolved.quality, Quality::Lossless);
        assert_eq!(resolved.sample_rate, Some(SAMPLE_RATE));
        let StreamSource::Url(url) = resolved.source else {
            unreachable!("FakeStreamResolver only ever returns StreamSource::Url")
        };
        assert!(url.starts_with(SCHEME));
    }

    #[test]
    fn the_handle_round_trips_a_valid_wav() {
        let resolver = FakeStreamResolver::new();
        let resolved =
            pollster::block_on(resolver.resolve(TrackId::new("t1"), QualityPreference::Max))
                .unwrap();
        let StreamSource::Url(url) = resolved.source else {
            unreachable!("FakeStreamResolver only ever returns StreamSource::Url")
        };
        let bytes = resolver.take_bytes(&url).expect("handle should resolve");
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert!(
            resolver.take_bytes(&url).is_none(),
            "handle is consumed once"
        );
    }

    #[test]
    fn low_and_high_preferences_map_to_distinct_qualities() {
        let resolver = FakeStreamResolver::new();
        let high =
            pollster::block_on(resolver.resolve(TrackId::new("t1"), QualityPreference::High))
                .unwrap();
        let low = pollster::block_on(resolver.resolve(TrackId::new("t1"), QualityPreference::Low))
            .unwrap();
        assert_eq!(high.quality, Quality::High);
        assert_eq!(low.quality, Quality::Normal);
    }
}
