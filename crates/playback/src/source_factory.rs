use app_core::{CoreError, DashSegments, DashStream, ReplayGainTags, StreamSource};
use audio_engine::replaygain::ReplayGainInfo;
use audio_engine::source::{
    AudioSource, DashSegments as EngineSegments, DashSource, DashStream as EngineDash, FileSource,
    HttpSource,
};

/// Builds the `audio-engine` byte source a `StreamSource` describes: a `Dash` segment set
/// (hi-res), or one URL — `http(s)://` for the real TIDAL BTS case, `file://` for local
/// fixtures (this crate's own tests, see `engine_player.rs`'s test module).
///
/// Opening a `DashSource` already starts its fetch thread on the init segment, so a
/// gapless prefetch (`load::resolve_and_queue_next`) has the next track's first segments
/// in hand well before the boundary — the same lead time `HttpSource`'s read-ahead gives
/// a BTS track.
pub(crate) fn build_source(source: &StreamSource) -> Result<Box<dyn AudioSource>, CoreError> {
    match source {
        StreamSource::Url(url) => {
            if let Some(path) = url.strip_prefix("file://") {
                FileSource::open(path)
                    .map(|source| Box::new(source) as Box<dyn AudioSource>)
                    .map_err(|err| CoreError::Other(err.to_string()))
            } else if url.starts_with("http://") || url.starts_with("https://") {
                HttpSource::open(url.clone())
                    .map(|source| Box::new(source) as Box<dyn AudioSource>)
                    .map_err(|err| CoreError::Other(err.to_string()))
            } else {
                Err(CoreError::Other(format!(
                    "unsupported stream url scheme: {url}"
                )))
            }
        }
        StreamSource::Dash(stream) => DashSource::open(to_engine_dash(stream))
            .map(|source| Box::new(source) as Box<dyn AudioSource>)
            .map_err(|err| CoreError::Other(err.to_string())),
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

/// `app-core`'s wire-agnostic ReplayGain tags -> the engine's own gain/peak type.
pub(crate) fn to_engine_gain(tags: ReplayGainTags) -> ReplayGainInfo {
    ReplayGainInfo {
        track_gain_db: tags.track_gain_db,
        track_peak: tags.track_peak,
        album_gain_db: tags.album_gain_db,
        album_peak: tags.album_peak,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unsupported_scheme_is_a_core_error_not_a_panic() {
        let result = build_source(&StreamSource::Url("ftp://example.com/track".to_string()));
        assert!(result.is_err());
    }

    #[test]
    fn a_missing_file_is_a_core_error_not_a_panic() {
        let result = build_source(&StreamSource::Url(
            "file:///no/such/file-ever.flac".to_string(),
        ));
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
