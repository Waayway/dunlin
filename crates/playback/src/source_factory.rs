use std::sync::Arc;

use app_core::{CoreError, DashSegments, DashStream, ReplayGainTags, StreamSource};
use audio_engine::engine::TrackGain;
use audio_engine::loudness::LoudnessMeasurement;
use audio_engine::replaygain::ReplayGainInfo;
use audio_engine::source::{
    AudioSource, DashSegments as EngineSegments, DashSource, DashStream as EngineDash, FileSource,
    HttpSource, StallCounters,
};

/// Builds the `audio-engine` byte source a `StreamSource` describes: a `Dash` segment set
/// (hi-res), or one URL — `http(s)://` for the real TIDAL BTS case, `file://` for local
/// fixtures (this crate's own tests, see `engine_player.rs`'s test module).
///
/// Opening a `DashSource` already starts its fetch thread on the init segment, so a
/// gapless prefetch (`load::resolve_and_queue_next`) has the next track's first segments
/// in hand well before the boundary — the same lead time `HttpSource`'s read-ahead gives
/// a BTS track.
///
/// `stall` is where a blocked read reports itself (phase 22a's network-stall counter);
/// `None` only in this module's own tests, which never read from the source they build.
pub(crate) fn build_source(
    source: &StreamSource,
    stall: Option<&Arc<StallCounters>>,
) -> Result<Box<dyn AudioSource>, CoreError> {
    match source {
        StreamSource::Url(url) => {
            if let Some(path) = url.strip_prefix("file://") {
                FileSource::open(path)
                    .map(|source| Box::new(source) as Box<dyn AudioSource>)
                    .map_err(|err| CoreError::Other(err.to_string()))
            } else if url.starts_with("http://") || url.starts_with("https://") {
                HttpSource::with_stalls(url.clone(), Default::default(), stall.cloned())
                    .map(|source| Box::new(source) as Box<dyn AudioSource>)
                    .map_err(|err| CoreError::Other(err.to_string()))
            } else {
                Err(CoreError::Other(format!(
                    "unsupported stream url scheme: {url}"
                )))
            }
        }
        StreamSource::Dash(stream) => {
            DashSource::with_stalls(to_engine_dash(stream), Default::default(), stall.cloned())
                .map(|source| Box::new(source) as Box<dyn AudioSource>)
                .map_err(|err| CoreError::Other(err.to_string()))
        }
        // `StreamSource` is `#[non_exhaustive]`, so this arm is required even with
        // every variant above handled.
        _ => Err(CoreError::Other("unsupported stream source".to_string())),
    }
}

/// `app-core`'s wire-agnostic DASH description -> the engine's own. Same split (and same
/// reason) as `to_engine_gain` below: neither crate depends on the other.
pub(crate) fn to_engine_dash(stream: &DashStream) -> EngineDash {
    EngineDash {
        init_url: stream.init_url.clone(),
        segments: match &stream.segments {
            DashSegments::Urls(urls) => EngineSegments::Urls(urls.clone()),
            DashSegments::Template {
                template,
                start_number,
                count,
            } => EngineSegments::Template {
                template: template.clone(),
                start_number: *start_number,
                count: *count,
            },
        },
        segment_durations: stream.segment_durations.clone(),
        total_duration: stream.total_duration,
        sample_rate: stream.sample_rate,
    }
}

/// Everything the engine needs to know about one track's level: the tags the resolver
/// found, plus whatever a previous play of it measured (`None` until the loudness cache
/// is asked, which is `load`'s job).
pub(crate) fn to_track_gain(
    resolved: &app_core::ResolvedStream,
    measured: Option<app_core::TrackLoudness>,
) -> TrackGain {
    TrackGain {
        tags: resolved.replay_gain.map(to_engine_gain),
        measured: measured.map(to_engine_loudness),
    }
}

/// `app-core`'s wire-agnostic ReplayGain tags -> the engine's own gain/peak type.
pub(crate) fn to_engine_gain(tags: ReplayGainTags) -> ReplayGainInfo {
    ReplayGainInfo {
        track_gain_db: tags.track_gain_db,
        track_peak: tags.track_peak,
        album_gain_db: tags.album_gain_db,
        album_peak: tags.album_peak,
    }
}

/// `app-core`'s stored measurement -> the engine's own. Same split and same reason as
/// [`to_engine_gain`].
pub(crate) fn to_engine_loudness(loudness: app_core::TrackLoudness) -> LoudnessMeasurement {
    LoudnessMeasurement {
        integrated_lufs: loudness.integrated_lufs,
        peak: loudness.peak,
    }
}

/// The way back: what the engine measured, in the form the cache stores.
pub(crate) fn to_core_loudness(measured: LoudnessMeasurement) -> app_core::TrackLoudness {
    app_core::TrackLoudness {
        integrated_lufs: measured.integrated_lufs,
        peak: measured.peak,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unsupported_scheme_is_a_core_error_not_a_panic() {
        let result = build_source(
            &StreamSource::Url("ftp://example.com/track".to_string()),
            None,
        );
        assert!(result.is_err());
    }

    #[test]
    fn a_missing_file_is_a_core_error_not_a_panic() {
        let result = build_source(
            &StreamSource::Url("file:///no/such/file-ever.flac".to_string()),
            None,
        );
        assert!(result.is_err());
    }

    #[test]
    fn a_dash_stream_maps_field_for_field_into_the_engines_own_type() {
        let stream = DashStream {
            init_url: "https://cdn.example/init.mp4".to_string(),
            segments: DashSegments::Template {
                template: "https://cdn.example/seg-$Number$.m4s".to_string(),
                start_number: 2,
                count: 3,
            },
            segment_durations: vec![std::time::Duration::from_millis(500)],
            total_duration: Some(std::time::Duration::from_millis(500)),
            sample_rate: Some(96_000),
        };
        let engine = to_engine_dash(&stream);
        assert_eq!(engine.init_url, stream.init_url);
        assert_eq!(
            engine.segments,
            EngineSegments::Template {
                template: "https://cdn.example/seg-$Number$.m4s".to_string(),
                start_number: 2,
                count: 3,
            }
        );
        assert_eq!(engine.segment_durations, stream.segment_durations);
        assert_eq!(engine.total_duration, stream.total_duration);
        assert_eq!(engine.sample_rate, Some(96_000));
    }

    #[test]
    fn explicit_dash_segment_urls_survive_the_mapping() {
        let stream = DashStream {
            init_url: "https://cdn.example/init.mp4".to_string(),
            segments: DashSegments::Urls(vec!["https://cdn.example/a.m4s".to_string()]),
            segment_durations: vec![],
            total_duration: None,
            sample_rate: None,
        };
        assert_eq!(
            to_engine_dash(&stream).segments,
            EngineSegments::Urls(vec!["https://cdn.example/a.m4s".to_string()])
        );
    }

    #[test]
    fn a_measurement_maps_both_ways_without_losing_anything() {
        let stored = app_core::TrackLoudness::new(-9.03, 0.5);
        let engine = to_engine_loudness(stored);
        assert_eq!(engine.integrated_lufs, -9.03);
        assert_eq!(engine.peak, 0.5);
        assert_eq!(to_core_loudness(engine), stored);
    }

    #[test]
    fn a_track_gain_carries_the_tags_and_the_measurement_together() {
        let resolved = app_core::ResolvedStream {
            source: StreamSource::Url("file:///tone.flac".to_string()),
            quality: app_core::Quality::Lossless,
            codec: "flac".to_string(),
            sample_rate: Some(44_100),
            bit_depth: Some(16),
            replay_gain: Some(ReplayGainTags {
                track_gain_db: Some(-4.59),
                track_peak: Some(0.94),
                album_gain_db: None,
                album_peak: None,
            }),
        };
        let gain = to_track_gain(&resolved, Some(app_core::TrackLoudness::new(-9.0, 0.5)));
        assert_eq!(gain.tags.and_then(|tags| tags.track_gain_db), Some(-4.59));
        assert_eq!(gain.measured.map(|m| m.integrated_lufs), Some(-9.0));

        // An untagged track with nothing measured is the engine's "know nothing" case.
        let bare = app_core::ResolvedStream {
            replay_gain: None,
            ..resolved
        };
        assert_eq!(to_track_gain(&bare, None), TrackGain::default());
    }

    #[test]
    fn gain_tags_map_field_for_field() {
        let tags = ReplayGainTags {
            track_gain_db: Some(-4.59),
            track_peak: Some(0.94),
            album_gain_db: None,
            album_peak: None,
        };
        let gain = to_engine_gain(tags);
        assert_eq!(gain.track_gain_db, Some(-4.59));
        assert_eq!(gain.track_peak, Some(0.94));
        assert_eq!(gain.album_gain_db, None);
        assert_eq!(gain.album_peak, None);
    }
}
