use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use app_core::{CoreError, LoudnessCache, QualityPreference, StreamResolver, Track};
use audio_engine::engine::{Command, TrackMeta};
use audio_engine::source::StallCounters;

use crate::buffer_ahead_cell::BufferAheadCell;
use crate::source_factory::{self, Spool};
use crate::state_hub::StateHub;

/// Resolves `track` and sends `Load` + `Play` to the engine. Used both by `Player`
/// methods (awaited directly by whoever called them, e.g. `app-ui` via
/// `services.background`) and, wrapped through `events::spawn`, by the event thread's
/// failed-track-skip and non-gapless fallback paths.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn resolve_and_load(
    hub: &StateHub,
    sender: &Sender<Command>,
    resolver: &dyn StreamResolver,
    loudness: &dyn LoudnessCache,
    preference: QualityPreference,
    stall: &Arc<StallCounters>,
    spool_dir: &Path,
    buffer_ahead: &BufferAheadCell,
    track: Track,
) -> Result<(), CoreError> {
    hub.mutate(|inner| {
        inner.state.buffering = true;
        inner.state.error = None;
        // Whatever reason brought us here, a track is now on its way to the engine, so a
        // restored queue is no longer waiting for its first resolve.
        inner.needs_load = false;
    });

    let resolved = match resolver.resolve(track.id.clone(), preference).await {
        Ok(resolved) => resolved,
        Err(err) => {
            fail(hub, &err);
            return Err(err);
        }
    };
    let spool = Spool {
        dir: spool_dir,
        ahead: buffer_ahead.get(),
    };
    let source = match source_factory::build_source(&resolved.source, Some(stall), &spool) {
        Ok(source) => source,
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
    });

    let _ = sender.send(Command::Load { source, hint, gain });
    let _ = sender.send(Command::Play);
    Ok(())
}

/// Resolves `track` and sends `QueueNext`, caching the resolved stream so `TrackStarted`
/// can pick up its quality/codec the moment the engine confirms the gapless switch. Only
/// ever triggered reactively from the event thread (there is no `Player` method for
/// "prefetch now") — see `events::spawn`.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn resolve_and_queue_next(
    hub: &StateHub,
    sender: &Sender<Command>,
    resolver: &dyn StreamResolver,
    loudness: &dyn LoudnessCache,
    preference: QualityPreference,
    stall: &Arc<StallCounters>,
    spool_dir: &Path,
    buffer_ahead: &BufferAheadCell,
    track: Track,
) -> Result<(), CoreError> {
    let resolved = resolver.resolve(track.id.clone(), preference).await?;
    let spool = Spool {
        dir: spool_dir,
        ahead: buffer_ahead.get(),
    };
    let source = source_factory::build_source(&resolved.source, Some(stall), &spool)?;
    let gain = source_factory::to_track_gain(&resolved, loudness.get(&track.id));
    let hint = TrackMeta {
        title: Some(track.title.clone()),
        duration_hint: Some(track.duration.as_std()),
    };

    hub.mutate(|inner| {
        inner.pending_next = Some(resolved);
        inner.expecting_gapless_continue = true;
    });

    let _ = sender.send(Command::QueueNext { source, hint, gain });
    Ok(())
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
#[allow(clippy::too_many_arguments)]
pub(crate) async fn load_with_retry(
    hub: &StateHub,
    sender: &Sender<Command>,
    resolver: &dyn StreamResolver,
    loudness: &dyn LoudnessCache,
    preference: QualityPreference,
    stall: &Arc<StallCounters>,
    spool_dir: &Path,
    buffer_ahead: &BufferAheadCell,
    mut track: Track,
) {
    loop {
        if resolve_and_load(
            hub,
            sender,
            resolver,
            loudness,
            preference,
            stall,
            spool_dir,
            buffer_ahead,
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
