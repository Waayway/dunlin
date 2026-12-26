use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender};
use std::time::Duration;

use app_core::{
    BackgroundRuntime, BoxFuture, CrossfadeSecs, FilterState, LoudnessCache, OutputInfo,
    OutputKind, PlayContext, PlayReporter, PlaybackSpeed, PlaybackStatus, RadioSource, StreamInfo,
    StreamResolver, Track, TrackDuration,
};
use app_radio::{RadioSeed, StationLimits};
use audio_engine::engine::{Command, EngineEvent, EngineEvents, PlaybackState};
use audio_engine::source::StallCounters;

use crate::audio_cache_cell::AudioCacheCell;
use crate::autoplay;
use crate::autoplay_cell::AutoplayCell;
use crate::buffer_ahead_cell::BufferAheadCell;
use crate::eq_profiles_cell::EqProfilesCell;
use crate::equalizer_curve::equalizer_command;
use crate::load::{self, resolve_and_queue_next};
use crate::prefetch;
use crate::source_deps::SourceDeps;
use crate::state_hub::{Inner, StateHub};

const POLL_INTERVAL: Duration = Duration::from_millis(100);

/// Everything the event thread needs beyond the engine's own channels, bundled so
/// passing it to a reactive background task (`spawn`) is one clone instead of four.
#[derive(Clone)]
pub(crate) struct Deps {
    pub(crate) resolver: Arc<dyn StreamResolver>,
    pub(crate) reporter: Arc<dyn PlayReporter>,
    pub(crate) background: Arc<dyn BackgroundRuntime>,
    pub(crate) preference: Arc<crate::quality_cell::QualityCell>,
    /// Read on every position tick: a crossfade has to be prefetched earlier than a
    /// gapless boundary does. See [`crate::crossfade_cell::CrossfadeCell`].
    pub(crate) crossfade: Arc<crate::crossfade_cell::CrossfadeCell>,
    /// Read on every position tick too, and for the same reason: the prefetch's lead
    /// times are wall-clock while the position is track time. See
    /// [`crate::speed_cell::SpeedCell`].
    pub(crate) speed: Arc<crate::speed_cell::SpeedCell>,
    /// Read on every resolve (what a previous play measured) and written when the engine
    /// reports a measurement, which is the only place in the app that writes it.
    pub(crate) loudness: Arc<dyn LoudnessCache>,
    /// Read on every `EngineEvent::OutputChanged`, to resolve which profile the newly
    /// current output should play. See [`crate::engine_player::EnginePlayer`]'s own
    /// field of the same type, which `PlayerSettings::set_equalizer_profiles` writes.
    pub(crate) eq_profiles: Arc<EqProfilesCell>,
    /// Shared with every source the event thread's loads build, so a blocked read
    /// reports into the one counter `EnginePlayer::network_stats` reads back from. Reset
    /// per track on `EngineEvent::TrackStarted`, below.
    pub(crate) stall: Arc<StallCounters>,
    /// Where a spooled source writes, and whether to spool at all — read on every load
    /// and prefetch this thread drives, same as `stall`. See
    /// [`crate::source_factory::Spool`].
    pub(crate) spool_dir: Arc<PathBuf>,
    pub(crate) buffer_ahead: Arc<BufferAheadCell>,
    /// The local track cache (D17/phase 22b) and whether it is on — read on every load
    /// and prefetch this thread drives, same as `spool_dir`/`buffer_ahead`.
    pub(crate) audio_cache: Arc<audio_cache::AudioCache>,
    pub(crate) audio_cache_enabled: Arc<AudioCacheCell>,
    /// Radio candidates for the autoplay fetch (phase 25/D18) — read only from this
    /// thread, when [`autoplay::should_fetch`] says a queue just ran out.
    pub(crate) radio: Arc<dyn RadioSource>,
    /// The live block/AI/clean-edition filter, read fresh at fetch time so a filter
    /// change made while TIDAL was answering still applies to what gets queued — same
    /// reasoning as `app-ui`'s manual "Start radio" step.
    pub(crate) filter: Arc<FilterState>,
    pub(crate) autoplay_enabled: Arc<AutoplayCell>,
}

impl Deps {
    /// Bundles the pieces `load.rs`'s functions take as one `SourceDeps`, borrowed from
    /// this `Deps`'s own owned `Arc`s.
    fn source_deps(&self) -> SourceDeps<'_> {
        SourceDeps {
            stall: &self.stall,
            spool_dir: &self.spool_dir,
            buffer_ahead: &self.buffer_ahead,
            audio_cache: &self.audio_cache,
            audio_cache_enabled: &self.audio_cache_enabled,
        }
    }
}

/// Drains the engine's event stream for as long as `shutdown` is unset, translating each
/// `EngineEvent` into `StateHub` updates and reacting (gapless prefetch, failed-track
/// skip, play reporting) as needed. A short poll interval (rather than a blocking `recv`)
/// is what lets `EnginePlayer::drop` get this thread to exit promptly instead of only
/// noticing a channel disconnect it may never see (see `engine_player.rs`'s field order
/// and `Drop` impl for why the disconnect alone cannot be relied on).
pub(crate) fn run(
    events: EngineEvents,
    hub: Arc<StateHub>,
    sender: Sender<Command>,
    deps: Deps,
    shutdown: Arc<AtomicBool>,
) {
    while !shutdown.load(Ordering::Relaxed) {
        match events.recv_timeout(POLL_INTERVAL) {
            Ok(event) => handle_event(event, &hub, &sender, &deps),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn handle_event(event: EngineEvent, hub: &Arc<StateHub>, sender: &Sender<Command>, deps: &Deps) {
    match event {
        EngineEvent::StateChanged(state) => {
            hub.mutate(|inner| inner.state.status = map_status(state));
        }
        EngineEvent::Position(position) => {
            let position = TrackDuration::from(position);
            let (candidate, autoplay_seed) = hub.mutate(|inner| {
                credit_listen_time(inner, position);
                inner.state.position = position;
                let candidate = prefetch_candidate(inner, deps.crossfade.get(), deps.speed.get());
                // Autoplay (phase 25/D18): checked on every position tick, not just
                // `TrackStarted`, since `TrackStarted` only ever fires for the engine's
                // own gapless/crossfade continuation — a fresh `Load` (the first track
                // of a session, an explicit skip, a retried failure) never emits it, and
                // a queue of exactly one track never would otherwise fetch at all. A
                // tick is frequent enough (`POLL_INTERVAL`-ish) that this still reaches
                // "right after the last track starts" for practical purposes, and
                // `autoplay_fetch_in_flight` keeps it to one fetch per queue end.
                let autoplay_seed = autoplay::should_fetch(
                    &inner.queue,
                    deps.autoplay_enabled.get(),
                    inner.autoplay_fetch_in_flight,
                )
                .then(|| {
                    inner.autoplay_fetch_in_flight = true;
                    (
                        inner.queue.generation(),
                        autoplay::seed_tracks(&inner.queue),
                    )
                });
                (candidate, autoplay_seed)
            });
            if let Some(next_track) = candidate {
                spawn(
                    hub.clone(),
                    sender.clone(),
                    deps.clone(),
                    move |hub, sender, deps| {
                        Box::pin(async move {
                            if let Err(err) = resolve_and_queue_next(
                                &hub,
                                &sender,
                                deps.resolver.as_ref(),
                                deps.loudness.as_ref(),
                                deps.preference.get(),
                                &deps.source_deps(),
                                next_track,
                            )
                            .await
                            {
                                // Not fatal: the current track keeps playing normally,
                                // and the non-gapless fallback at `TrackEnded` (which
                                // retries through `load::load_with_retry`) picks up the
                                // slack once it naturally ends.
                                tracing::warn!(%err, "gapless prefetch failed");
                            }
                        })
                    },
                );
            }
            if let Some((generation, seed_tracks)) = autoplay_seed {
                spawn_autoplay(
                    hub.clone(),
                    sender.clone(),
                    deps.clone(),
                    generation,
                    seed_tracks,
                );
            }
        }
        EngineEvent::TrackEnded => {
            let to_load = hub.mutate(|inner| {
                let position = inner.state.position;
                finish_current_listen(inner, position, deps.reporter.as_ref());
                if inner.expecting_gapless_continue {
                    return None;
                }
                let next = inner.queue.advance().cloned();
                // Off stops with the queue's index untouched (see `Queue::advance`), so
                // nothing left to play here means the queue has genuinely run out —
                // not transiently empty mid-transition, since a gapless continuation
                // already returned above. The player must not go on showing the track
                // that just finished as if it were still loaded.
                if next.is_none() {
                    end_queue(inner);
                }
                next
            });
            if let Some(next_track) = to_load {
                spawn_load(hub.clone(), sender.clone(), deps.clone(), next_track);
            }
        }
        EngineEvent::TrackStarted { .. } => {
            let started = hub.mutate(|inner| {
                if inner.expecting_gapless_continue {
                    inner.queue.advance();
                    inner.expecting_gapless_continue = false;
                    inner.prefetch_attempted_for_index = None;
                    if let Some(resolved) = inner.pending_next.take() {
                        inner.current_quality_codec = Some((resolved.quality, resolved.codec));
                    }
                }
                inner.state.buffering = false;
                inner.state.error = None;
                inner.consecutive_failures = 0;
                inner.last_credit_position = None;
                start_new_listen_tracker(inner);
                start_cache_promotion_tracker(inner);
                recompute_stream_info(inner);
                let current = inner.queue.current().map(|track| track.id.clone());
                let next = inner.queue.peek_next().map(|track| track.id.clone());
                (current, next)
            });
            // Resets the per-track half of the network-stall counter at the one place
            // that reliably knows a new track just became current, gapless or not.
            if let Some(track) = &started.0 {
                deps.stall.track_started(track.as_str());
            }
            // Never evict the track actually playing or queued up next (D17/phase 22b),
            // the one place that reliably knows both the moment either changes.
            deps.audio_cache.set_protected(
                [started.0, started.1]
                    .into_iter()
                    .flatten()
                    .map(|id| id.as_str().to_string()),
            );
        }
        // The engine emits this just before the `TrackEnded` of the track it measured, so
        // the queue has not moved on yet and `current()` is still that track.
        EngineEvent::LoudnessMeasured(measured) => {
            let track = hub.mutate(|inner| inner.queue.current().map(|track| track.id.clone()));
            if let Some(track) = track {
                deps.loudness
                    .store(&track, crate::source_factory::to_core_loudness(measured));
            }
        }
        EngineEvent::Error(message) => {
            tracing::warn!(
                target: "playback",
                error = %message,
                "the audio engine reported an error; moving on to the next track"
            );
            let to_load = hub.mutate(|inner| {
                inner.state.buffering = false;
                inner.state.error = Some(message.clone());
                inner.consecutive_failures += 1;
                let position = inner.state.position;
                finish_current_listen(inner, position, deps.reporter.as_ref());
                if inner.consecutive_failures >= load::MAX_CONSECUTIVE_FAILURES {
                    // Gives up on the queue entirely rather than leaving the track
                    // that failed looking current — `end_queue` leaves `state.error`
                    // alone, so the message set just above is still what the empty
                    // player bar shows.
                    end_queue(inner);
                    None
                } else {
                    inner.queue.advance().cloned()
                }
            });
            if let Some(next_track) = to_load {
                spawn_load(hub.clone(), sender.clone(), deps.clone(), next_track);
            }
        }
        EngineEvent::FormatChanged {
            sample_rate,
            bit_depth,
            ..
        } => {
            hub.mutate(|inner| {
                inner.current_format = Some((sample_rate, bit_depth));
                inner.state.buffering = false;
                recompute_stream_info(inner);
            });
        }
        EngineEvent::OutputChanged { name } => {
            // Desktop's only source of "which output is current" — cpal resolves a
            // real device name, so the kind is unknown here (`OutputKind::Other`) and
            // the key is that same name. Android's sink never reports one (its route
            // comes from `Player::set_output_hint` instead), so this arm never fires
            // there — see `AudioSink::output_name`'s own doc comment.
            let info = name.map(|name| {
                OutputInfo::new(
                    app_core::OutputKey::new(name.clone()),
                    name,
                    OutputKind::Other,
                )
            });
            hub.mutate(|inner| inner.state.current_output = info.clone());
            let (default, output_equalizers) = deps.eq_profiles.get();
            let resolved = app_core::active_equalizer(
                &default,
                &output_equalizers,
                info.as_ref().map(|info| &info.key),
            )
            .clone();
            let _ = sender.send(equalizer_command(&resolved));
        }
    }
}

fn map_status(state: PlaybackState) -> PlaybackStatus {
    match state {
        PlaybackState::Playing => PlaybackStatus::Playing,
        PlaybackState::Paused => PlaybackStatus::Paused,
        PlaybackState::Stopped => PlaybackStatus::Stopped,
    }
}

/// Clears everything about *what is loaded* once the queue has genuinely run out —
/// repeat off at the last track, or every automatic retry exhausted — so
/// `PlayerState::current_track` goes back to `None` instead of going on showing the
/// track that just finished or failed. Session-wide state that has nothing to do with
/// which track is loaded (`volume`, `speed`, `quality`, `current_output`) and
/// `state.error` (the caller's business — a natural end has none to keep, a give-up
/// keeps the message it just set) are left untouched; shuffle and repeat survive too,
/// same as starting a new queue keeps them (`EnginePlayer::load_queue`). Also called
/// from `load::load_with_retry`, the other place that gives up after
/// `MAX_CONSECUTIVE_FAILURES`.
pub(crate) fn end_queue(inner: &mut Inner) {
    inner.queue.load(Vec::new(), 0, crate::queue_ops::seed());
    inner.context = PlayContext::default();
    inner.context_title = None;
    inner.state.status = PlaybackStatus::Stopped;
    inner.state.position = TrackDuration::ZERO;
    inner.state.stream = None;
    inner.state.buffering = false;
    inner.current_quality_codec = None;
    inner.current_format = None;
    inner.pending_next = None;
    inner.expecting_gapless_continue = false;
    inner.prefetch_attempted_for_index = None;
    inner.consecutive_failures = 0;
    inner.needs_load = false;
    inner.last_credit_position = None;
    inner.cache_promotion = None;
    inner.pending_cache_keep = None;
}

/// Credits time actually spent playing since the last tick — never a seek's jump (a seek
/// clears `last_credit_position`, see `EnginePlayer::seek`) and never paused time (ticks
/// stop arriving as fast while paused, and the status guard below also protects a tick
/// that was already in flight when a pause took effect).
fn credit_listen_time(inner: &mut Inner, position: TrackDuration) {
    if inner.state.status != PlaybackStatus::Playing {
        inner.last_credit_position = None;
        return;
    }
    if let Some(last) = inner.last_credit_position
        && position >= last
    {
        let step = TrackDuration::from_secs(position.as_secs() - last.as_secs());
        if let Some(tracker) = inner.listen_tracker.as_mut() {
            tracker.credit_playback(step);
        }
        if let Some(cache_promotion) = inner.cache_promotion.as_mut() {
            cache_promotion.credit_playback(step);
        }
    }
    inner.last_credit_position = Some(position);
}

fn prefetch_candidate(
    inner: &mut Inner,
    crossfade: CrossfadeSecs,
    speed: PlaybackSpeed,
) -> Option<Track> {
    if inner.expecting_gapless_continue {
        return None;
    }
    let index = inner.queue.index()?;
    if inner.prefetch_attempted_for_index == Some(index) {
        return None;
    }
    let current = inner.queue.current()?;
    if !prefetch::should_prefetch(
        inner.state.position.as_std(),
        current.duration.as_std(),
        crossfade,
        speed,
    ) {
        return None;
    }
    let next = inner.queue.peek_next()?.clone();
    inner.prefetch_attempted_for_index = Some(index);
    Some(next)
}

pub(crate) fn finish_current_listen(
    inner: &mut Inner,
    end_position: TrackDuration,
    reporter: &dyn PlayReporter,
) {
    if let Some(mut tracker) = inner.listen_tracker.take()
        && let Some(listen) = tracker.finish(now_ms(), end_position)
    {
        reporter.report(listen);
    }
}

fn start_new_listen_tracker(inner: &mut Inner) {
    if let Some(track) = inner.queue.current() {
        let quality = inner
            .current_quality_codec
            .as_ref()
            .map(|(quality, _)| *quality)
            .unwrap_or(track.quality);
        inner.listen_tracker = Some(app_core::ListenTracker::start(
            track.id.clone(),
            inner.context.clone(),
            quality,
            track.duration,
            now_ms(),
        ));
    }
}

/// The local-cache sibling of `start_new_listen_tracker`: restarted at every
/// `TrackStarted`, gapless or not, from whichever `should_keep` flag `load.rs` staged
/// in `pending_cache_keep` for the track that just became current — `None` when the
/// cache is off or the track was itself a cache hit (see `load.rs`).
fn start_cache_promotion_tracker(inner: &mut Inner) {
    // Always overwritten, never left stale: a track that starts with nothing pending
    // (the cache is off, or this track was itself a cache hit) must not go on crediting
    // playback time towards whatever the previous track's tracker was protecting.
    inner.cache_promotion = match (inner.pending_cache_keep.take(), inner.queue.current()) {
        (Some(should_keep), Some(track)) => Some(crate::cache_promotion::CachePromotion::start(
            track.duration,
            should_keep,
        )),
        _ => None,
    };
}

fn recompute_stream_info(inner: &mut Inner) {
    if let Some((quality, codec)) = inner.current_quality_codec.clone() {
        let (sample_rate, bit_depth) = inner.current_format.unwrap_or((0, None));
        inner.state.stream = Some(StreamInfo {
            quality,
            codec,
            sample_rate: (sample_rate != 0).then_some(sample_rate),
            bit_depth: bit_depth.and_then(|bits| u8::try_from(bits).ok()),
        });
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Resolves and loads `track`, cascading through consecutive queue tracks on failure
/// (`load::load_with_retry`) — the automatic path, for a natural non-gapless boundary or
/// an engine-reported error; never used for an explicit `Player::next`/`previous`, which
/// surfaces a single track's failure instead of cascading past it.
fn spawn_load(hub: Arc<StateHub>, sender: Sender<Command>, deps: Deps, track: Track) {
    spawn(hub, sender, deps, move |hub, sender, deps| {
        Box::pin(async move {
            load::load_with_retry(
                &hub,
                &sender,
                deps.resolver.as_ref(),
                deps.loudness.as_ref(),
                deps.preference.get(),
                &deps.source_deps(),
                track,
            )
            .await;
        })
    });
}

/// Fetches and ranks a station for `seed_tracks` and appends whatever comes back to the
/// context queue (phase 25/D18) — the automatic twin of `app-ui`'s manual "Start radio"
/// step, built on the same core service (`app_radio::build_station`). `generation` is
/// `inner.queue.generation()` as it was the moment this fetch started: if the queue has
/// since been replaced (a new context loaded, or `events::end_queue`'s reset — both bump
/// it), the result is dropped instead of appending to whatever queue is current by the
/// time the network round trip finishes, and `autoplay_fetch_in_flight` is left alone
/// too, since it was already reset for the new generation when the queue was replaced.
/// On a matching generation, always clears `autoplay_fetch_in_flight` when it is done,
/// success or failure, so the *next* queue end (a chained autoplay) can fetch again.
fn spawn_autoplay(
    hub: Arc<StateHub>,
    sender: Sender<Command>,
    deps: Deps,
    generation: u64,
    seed_tracks: Vec<Track>,
) {
    spawn(hub, sender, deps, move |hub, _sender, deps| {
        Box::pin(async move {
            let seed = RadioSeed::from_queue(&seed_tracks);
            let result = app_radio::build_station(
                deps.radio.as_ref(),
                &seed,
                &deps.filter.current(),
                StationLimits::default(),
            )
            .await;
            hub.mutate(|inner| {
                if inner.queue.generation() != generation {
                    tracing::info!(
                        "dropping an autoplay fetch's result: its queue was replaced while it was in flight"
                    );
                    return;
                }
                inner.autoplay_fetch_in_flight = false;
                match result {
                    Ok(tracks) if !tracks.is_empty() => inner.queue.append_autoplay(tracks),
                    Ok(_) => {
                        tracing::info!(
                            "every autoplay candidate was already queued or filtered out"
                        );
                    }
                    Err(err) => {
                        tracing::warn!(%err, "no autoplay candidates for this queue");
                    }
                }
            });
        })
    });
}

/// Runs `make_future` to completion on a dedicated native thread, driven through
/// `deps.background` — needed because nothing else polls `BackgroundRuntime::run`'s
/// returned future for work reactively triggered from this plain (non-async) event-loop
/// thread, unlike `EnginePlayer`'s own `Player` methods, whose futures are polled by
/// whatever called them (`app-ui`, via the same `services.background` path every other
/// service call uses).
fn spawn(
    hub: Arc<StateHub>,
    sender: Sender<Command>,
    deps: Deps,
    make_future: impl FnOnce(Arc<StateHub>, Sender<Command>, Deps) -> BoxFuture<'static, ()>
    + Send
    + 'static,
) {
    let background = deps.background.clone();
    std::thread::spawn(move || {
        let future = make_future(hub, sender, deps);
        pollster::block_on(background.run(future));
    });
}
