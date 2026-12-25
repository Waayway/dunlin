use std::sync::Arc;
use std::sync::mpsc::Sender;

use app_core::{CoreError, LoudnessCache, QualityPreference, StreamResolver, Track};
use audio_engine::engine::{Command, TrackGain, TrackMeta};
use audio_engine::source::{AudioSource, FileSource};

use crate::source_deps::SourceDeps;
use crate::source_factory::{self, CacheWrite, Spool};
use crate::state_hub::StateHub;

/// Resolves `track` and sends `Load` + `Play` to the engine. Used both by `Player`
/// methods (awaited directly by whoever called them, e.g. `app-ui` via
/// `services.background`) and, wrapped through `events::spawn`, by the event thread's
/// failed-track-skip and non-gapless fallback paths.
pub(crate) async fn resolve_and_load(
    hub: &StateHub,
    sender: &Sender<Command>,
    resolver: &dyn StreamResolver,
    loudness: &dyn LoudnessCache,
    preference: QualityPreference,
    deps: &SourceDeps<'_>,
    track: Track,
) -> Result<(), CoreError> {
    hub.mutate(|inner| {
        inner.state.buffering = true;
        inner.state.error = None;
        // Whatever reason brought us here, a track is now on its way to the engine, so a
        // restored queue is no longer waiting for its first resolve.
        inner.needs_load = false;
    });

    // The cache-first lookup (D17/phase 22b): a hit skips the resolver entirely, so it
    // needs no network and no token — the whole point of caching a played track. A miss,
    // or a hit too low quality for what the setting now asks for, falls through exactly
    // like the cache was never asked.
    if deps.audio_cache_enabled.get()
        && let Some((source, quality)) = cache_hit_source(deps.audio_cache, &track, preference)
    {
        let hint = TrackMeta {
            title: Some(track.title.clone()),
            duration_hint: Some(track.duration.as_std()),
        };
        let gain = TrackGain {
            tags: None,
            measured: loudness
                .get(&track.id)
                .map(source_factory::to_engine_loudness),
        };
        hub.mutate(|inner| {
            inner.current_quality_codec = Some((quality, "cached".to_string()));
            inner.last_credit_position = None;
            // Already a complete file on disk; there is nothing left to promote.
            inner.pending_cache_keep = None;
        });
        let _ = sender.send(Command::Load { source, hint, gain });
        let _ = sender.send(Command::Play);
        return Ok(());
    }

    let resolved = match resolver.resolve(track.id.clone(), preference).await {
        Ok(resolved) => resolved,
        Err(err) => {
            fail(hub, &err);
            return Err(err);
        }
    };
    let spool = Spool {
        dir: deps.spool_dir,
        ahead: deps.buffer_ahead.get(),
    };
    let cache_write = cache_write_for(deps, &track, resolved.quality);
    let (source, should_keep) =
        match source_factory::build_source(&resolved.source, Some(deps.stall), &spool, cache_write)
        {
            Ok(result) => result,
            Err(err) => {
                fail(hub, &err);
                return Err(err);
            }
        };
    // What a previous play of this track measured, if leveling was on then and the track
    // had no tag. The engine decides what to do with it (tags still win) and whether
    // this play has to measure the track at all.
    let gain = source_factory::to_track_gain(&resolved, loudness.get(&track.id));
    let hint = TrackMeta {
        title: Some(track.title.clone()),
        duration_hint: Some(track.duration.as_std()),
    };

    hub.mutate(|inner| {
        inner.current_quality_codec = Some((resolved.quality, resolved.codec.clone()));
        inner.last_credit_position = None;
        inner.pending_cache_keep = should_keep;
    });

    let _ = sender.send(Command::Load { source, hint, gain });
    let _ = sender.send(Command::Play);
    Ok(())
}

/// Resolves `track` and sends `QueueNext`, caching the resolved stream so `TrackStarted`
/// can pick up its quality/codec the moment the engine confirms the gapless switch. Only
/// ever triggered reactively from the event thread (there is no `Player` method for
/// "prefetch now") — see `events::spawn`.
///
/// Deliberately does not consult the local cache the way [`resolve_and_load`] does: a
/// prefetched track is, by definition, not yet known to be played — reading it from the
/// cache would still touch disk and build a source for a track that might be skipped
/// before it ever starts, with none of the point of a cache hit (skipping the network)
/// since the prefetch itself never calls the network for anything the cache could
/// already have skipped. It is simpler, and no slower in the case that matters (the
/// track is actually played), to let the ordinary `resolve_and_load` path at the gapless
/// boundary find the cache hit once the track is truly current.
pub(crate) async fn resolve_and_queue_next(
    hub: &StateHub,
    sender: &Sender<Command>,
    resolver: &dyn StreamResolver,
    loudness: &dyn LoudnessCache,
    preference: QualityPreference,
    deps: &SourceDeps<'_>,
    track: Track,
) -> Result<(), CoreError> {
    let resolved = resolver.resolve(track.id.clone(), preference).await?;
    let spool = Spool {
        dir: deps.spool_dir,
        ahead: deps.buffer_ahead.get(),
    };
    let cache_write = cache_write_for(deps, &track, resolved.quality);
    let (source, should_keep) =
        source_factory::build_source(&resolved.source, Some(deps.stall), &spool, cache_write)?;
    let gain = source_factory::to_track_gain(&resolved, loudness.get(&track.id));
    let hint = TrackMeta {
        title: Some(track.title.clone()),
        duration_hint: Some(track.duration.as_std()),
    };

    hub.mutate(|inner| {
        inner.pending_next = Some(resolved);
        inner.expecting_gapless_continue = true;
        inner.pending_cache_keep = should_keep;
    });

    let _ = sender.send(Command::QueueNext { source, hint, gain });
    Ok(())
}

/// `None` when the cache is off; otherwise what `build_source` needs to offer the
/// freshly fetched download up for promotion once it has played enough.
fn cache_write_for<'a>(
    deps: &SourceDeps<'a>,
    track: &'a Track,
    quality: app_core::Quality,
) -> Option<CacheWrite<'a>> {
    deps.audio_cache_enabled.get().then(|| CacheWrite {
        cache: deps.audio_cache,
        track_id: track.id.as_str(),
        quality: source_factory::quality_tag(quality),
    })
}

/// A hit good enough to use without the network: opens the cached file directly (a
/// plain local read, exactly like seeking a track already on disk) and reports it in
/// [`audio_cache::AudioCache::hits`]/[`audio_cache::AudioCache::misses`]. Too low a
/// quality, or a file that turns out unreadable or corrupt, counts as a miss and falls
/// through to the resolver — an unreadable entry is also dropped from the cache so it
/// is not tried again next time.
fn cache_hit_source(
    cache: &Arc<audio_cache::AudioCache>,
    track: &Track,
    preference: QualityPreference,
) -> Option<(Box<dyn AudioSource>, app_core::Quality)> {
    let hit = cache.lookup(track.id.as_str())?;
    let cached_quality = source_factory::tag_to_quality(&hit.quality);
    let minimum = source_factory::minimum_quality(preference);
    if !source_factory::cached_quality_is_sufficient(cached_quality, minimum) {
        cache.record_miss();
        return None;
    }
    match FileSource::open(&hit.path) {
        Ok(file) => {
            cache.record_hit(track.id.as_str());
            Some((Box::new(file) as Box<dyn AudioSource>, cached_quality))
        }
        Err(error) => {
            tracing::warn!(
                %error,
                "a cached file could not be opened; dropping it and falling back to the network"
            );
            cache.invalidate(track.id.as_str());
            cache.record_miss();
            None
        }
    }
}

fn fail(hub: &StateHub, err: &CoreError) {
    // The player's `error` field reaches the UI, but a user reading the terminal (or a bug
    // report) saw nothing: a failed track was skipped without a trace. Log every failure.
    tracing::warn!(
        target: "playback",
        error = %app_core::error_chain(err),
        "a track failed before playback started"
    );
    hub.mutate(|inner| {
        inner.state.buffering = false;
        inner.state.error = Some(err.to_string());
    });
}

/// After this many tracks in a row fail to resolve/decode, stop trying rather than spin
/// forever on a queue that cannot play anything (e.g. every remaining track is
/// geo-blocked, or the network is down).
pub(crate) const MAX_CONSECUTIVE_FAILURES: u32 = 3;

/// Like [`resolve_and_load`], but on failure keeps advancing the queue and retrying
/// (counting consecutive failures) instead of leaving the queue stuck on a track that
/// never reaches the engine at all. Only `resolve_and_load`'s own failure (resolver or
/// source-build error, before anything is ever sent to the engine) needs this: a failure
/// the engine itself reports *after* a successful `Load` arrives as an `EngineEvent::Error`
/// instead, and is retried the same way from `events::handle_event`'s `Error` arm, which
/// calls this same function for the next track.
///
/// Used only for automatic queue advancement (natural end-of-track, or an engine error) —
/// never for an explicit `Player::next`/`previous`/`load_queue` call, which should surface
/// that one track's failure to the caller rather than silently cascading through the rest
/// of the queue.
pub(crate) async fn load_with_retry(
    hub: &StateHub,
    sender: &Sender<Command>,
    resolver: &dyn StreamResolver,
    loudness: &dyn LoudnessCache,
    preference: QualityPreference,
    deps: &SourceDeps<'_>,
    mut track: Track,
) {
    loop {
        if resolve_and_load(
            hub,
            sender,
            resolver,
            loudness,
            preference,
            deps,
            track.clone(),
        )
        .await
        .is_ok()
        {
            return;
        }
        let next = hub.mutate(|inner| {
            inner.consecutive_failures += 1;
            if inner.consecutive_failures >= MAX_CONSECUTIVE_FAILURES {
                // Gives up on the queue rather than leaving the last track that
                // failed to resolve looking current; `end_queue` leaves `state.error`
                // alone, so `fail`'s message above is still what the empty player bar
                // shows.
                crate::events::end_queue(inner);
                None
            } else {
                inner.queue.advance().cloned()
            }
        });
        match next {
            Some(next_track) => track = next_track,
            None => return,
        }
    }
}
