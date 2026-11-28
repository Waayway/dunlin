use app_core::{CoreError, ReplayGainTags, StreamSource};
use audio_engine::replaygain::ReplayGainInfo;
use audio_engine::source::{AudioSource, FileSource, HttpSource};

/// Builds the `audio-engine` byte source a `StreamSource` describes. Only `Url` exists
/// this slice (`StreamSource` is `#[non_exhaustive]` so phase 2c can add `Dash { .. }`
/// without breaking this match); `http(s)://` is the real TIDAL BTS case, `file://` is
/// for local fixtures (this crate's own tests, see `engine_player.rs`'s test module).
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
        // `StreamSource` is `#[non_exhaustive]` so phase 2c can add `Dash { .. }`.
        _ => Err(CoreError::Other(
            "unsupported stream source (hi-res DASH lands in a later phase)".to_string(),
        )),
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
