mod cache_write;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use app_core::{BufferAhead, CoreError, DashSegments, DashStream, ReplayGainTags, StreamSource};
use audio_engine::engine::TrackGain;
use audio_engine::loudness::LoudnessMeasurement;
use audio_engine::replaygain::ReplayGainInfo;
use audio_engine::source::{
    AudioSource, DashSegments as EngineSegments, DashSource, DashStream as EngineDash, FileSource,
    HttpSource, Promotion, SpoolConfig, StallCounters, spool_if_configured,
};

pub(crate) use cache_write::{
    CacheWrite, cached_quality_is_sufficient, minimum_quality, quality_tag, tag_to_quality,
};

/// Where spool files go and how far ahead to keep them — the two pieces `build_source`
/// needs beyond the stream itself. Bundled so a caller is not threading two more loose
/// arguments through `load.rs`/`queue_ops.rs`/`events.rs` next to `stall`.
pub(crate) struct Spool<'a> {
    pub dir: &'a Path,
    pub ahead: BufferAhead,
}

/// What `build_source` hands back: the byte source itself, and — only when a
/// [`CacheWrite`] was given — the flag the caller flips once the track has played
/// enough for [`audio_engine::source::spool::SpoolSource`]'s `Drop` to keep the file
/// instead of deleting it.
pub(crate) type BuiltSource = (Box<dyn AudioSource>, Option<Arc<AtomicBool>>);

/// Builds the `audio-engine` byte source a `StreamSource` describes: a `Dash` segment set
/// (hi-res), or one URL — `http(s)://` for the real TIDAL BTS case, `file://` for local
/// fixtures (this crate's own tests, see `engine_player.rs`'s test module). The second
/// half of the pair is `Some` only when `cache_write` was given: the flag a caller
/// flips once the track has played enough (D17/phase 22b's promotion rule, see
/// `load.rs`) for the `SpoolSource` this builds to keep its file instead of deleting it.
///
/// Opening a `DashSource` already starts its fetch thread on the init segment, so a
/// gapless prefetch (`load::resolve_and_queue_next`) has the next track's first segments
/// in hand well before the boundary — the same lead time `HttpSource`'s read-ahead gives
/// a BTS track. With `spool.ahead` set to `BufferAhead::Long` that prefetch also spools
/// the next track to disk in full while the current one plays (phase 22a) — both the
/// current and next track go through this same function, so there is nothing extra to
/// do at the boundary beyond what the gapless prefetch already does. A local `file://`
/// fixture is never spooled: it is already a plain file, and spooling would only hash
/// its name into a second, pointless copy.
///
/// `stall` is where a blocked read reports itself (phase 22a's network-stall counter);
/// `None` only in this module's own tests, which never read from the source they build.
pub(crate) fn build_source(
    source: &StreamSource,
    stall: Option<&Arc<StallCounters>>,
    spool: &Spool<'_>,
    cache_write: Option<CacheWrite<'_>>,
) -> Result<BuiltSource, CoreError> {
    match source {
        StreamSource::Url(url) => {
            if let Some(path) = url.strip_prefix("file://") {
                FileSource::open(path)
                    .map(|source| (Box::new(source) as Box<dyn AudioSource>, None))
                    .map_err(|err| CoreError::Other(err.to_string()))
            } else if url.starts_with("http://") || url.starts_with("https://") {
                HttpSource::with_stalls(url.clone(), Default::default(), stall.cloned())
                    .map(|source| spool_source(source, spool, url, cache_write))
                    .map_err(|err| CoreError::Other(err.to_string()))
            } else {
                Err(CoreError::Other(format!(
                    "unsupported stream url scheme: {url}"
                )))
            }
        }
        StreamSource::Dash(stream) => {
            DashSource::with_stalls(to_engine_dash(stream), Default::default(), stall.cloned())
                .map(|source| spool_source(source, spool, &stream.init_url, cache_write))
                .map_err(|err| CoreError::Other(err.to_string()))
        }
        // `StreamSource` is `#[non_exhaustive]`, so this arm is required even with
        // every variant above handled.
        _ => Err(CoreError::Other("unsupported stream source".to_string())),
    }
}

/// Wraps a freshly built network source in `spool_if_configured`, keyed by `key` (the
/// resolved URL — never the track's title). `BufferAhead::Standard` or too little free
/// space both make this a no-op, which is `audio_engine::source::spool_if_configured`'s
/// own job to decide. `cache_write.is_some()` forces full spooling regardless of
/// `spool.ahead`: there is no complete file to ever promote into the cache otherwise, so
/// turning the cache on implies downloading the whole track ahead of playback the same
/// way `BufferAhead::Long` already does, even if read-ahead itself is set to `Standard`.
fn spool_source(
    source: impl AudioSource + 'static,
    spool: &Spool<'_>,
    key: &str,
    cache_write: Option<CacheWrite<'_>>,
) -> BuiltSource {
    let ahead = if cache_write.is_some() {
        BufferAhead::Long
    } else {
        spool.ahead
    };
    let config = SpoolConfig {
        dir: spool.dir.to_path_buf(),
        ahead: to_engine_buffer_ahead(ahead),
    };
    let (promotion, should_keep) = match cache_write {
        Some(write) => {
            let should_keep = Arc::new(AtomicBool::new(false));
            let on_promote = promote_on_complete(
                Arc::clone(write.cache),
                write.track_id.to_string(),
                write.quality,
            );
            (
                Some(Promotion {
                    should_keep: Arc::clone(&should_keep),
                    on_promote,
                }),
                Some(should_keep),
            )
        }
        None => (None, None),
    };
    let source = spool_if_configured(Box::new(source), &config, key, promotion);
    (source, should_keep)
}

/// The callback a [`Promotion`] runs, with the finished spool file's own path, only when
/// the track played enough and the download is complete — see
/// `audio_engine::source::spool::SpoolSource`'s `Drop` for exactly when that is.
fn promote_on_complete(
    cache: Arc<audio_cache::AudioCache>,
    track_id: String,
    quality: &'static str,
) -> Box<dyn FnOnce(PathBuf) + Send> {
    Box::new(move |path| {
        let size = std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
        if let Err(error) = cache.promote(&track_id, quality, &path, size) {
            tracing::warn!(%error, "could not promote a finished download into the local track cache");
        }
    })
}

/// `app-core`'s wire-agnostic buffer-ahead setting -> the engine's own. Same split (and
/// same reason) as `to_engine_policy` in `engine_player.rs`: `audio-engine` stays free of
/// an `app-core` dependency.
pub(crate) fn to_engine_buffer_ahead(ahead: BufferAhead) -> audio_engine::source::BufferAhead {
    match ahead {
        BufferAhead::Standard => audio_engine::source::BufferAhead::Standard,
        BufferAhead::Long => audio_engine::source::BufferAhead::Long,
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
mod tests;
