use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

use app_core::{
    AudioCacheSettings, BackgroundRuntime, BoxFuture, BufferAhead, CoreError, CrossfadeSecs,
    EqualizerSettings, FilterState, LoudnessCache, LoudnessTarget, NetworkStats, OutputEq,
    OutputInfo, OutputKey, OutputRatePolicy, PlayContext, PlayReporter, PlaybackSpeed,
    PlaybackStatus, Player, PlayerSettings, PlayerState, QualityPreference, RadioSource,
    RepeatMode, ReplayGainMode, ShuffleMode, StreamResolver, Track, TrackDuration,
};
use audio_engine::engine::{Command, Engine, OutputRatePolicy as EngineRatePolicy};
use audio_engine::loudness::LevelingSettings;
use audio_engine::replaygain::ReplayGainSettings;
use audio_engine::sink::AudioSink;
use audio_engine::source::StallCounters;

use crate::audio_cache_cell::AudioCacheCell;
use crate::autoplay_cell::AutoplayCell;
use crate::buffer_ahead_cell::BufferAheadCell;
use crate::crossfade_cell::CrossfadeCell;
use crate::eq_profiles_cell::EqProfilesCell;
use crate::equalizer_curve::equalizer_command;
use crate::events;
use crate::load::resolve_and_load;
use crate::quality_cell::QualityCell;
use crate::queue_ops::{self, Ops};
use crate::source_deps::SourceDeps;
use crate::speed_cell::SpeedCell;
use crate::state_hub::StateHub;

/// A seek past this many seconds into the current track makes `previous()` restart it
/// instead of moving to the track before it, same as most media players.
const RESTART_THRESHOLD_SECS: u64 = 3;

/// `app_core::Player` over `audio-engine`'s `Engine`: resolves streams through an
/// injected `StreamResolver`, builds `audio-engine` sources for them (`source_factory`),
/// drives gapless prefetch and failed-track skip from the engine's own event stream
/// (`events.rs`), and reports finished listens through an injected `PlayReporter`
/// (policy: `app_core::ListenTracker`).
///
/// Field order matters for a clean shutdown: `command_sender` must drop before `engine`
/// so `Engine::drop`'s own thread-join does not wait on a `Sender` clone this struct
/// itself still held (see the `Drop` impl below and `events::run`'s doc comment).
pub struct EnginePlayer {
    command_sender: Sender<Command>,
    // Held only so `Engine::drop` (closing the *original* command sender and joining
    // the playback thread) runs when `EnginePlayer` is dropped; never read directly.
    #[allow(dead_code)]
    engine: Engine,
    hub: Arc<StateHub>,
    resolver: Arc<dyn StreamResolver>,
    reporter: Arc<dyn PlayReporter>,
    preference: Arc<QualityCell>,
    /// Measured loudness, remembered between plays. Shared with the event thread, which
    /// is what fills it; this struct's own `Player` methods read it on every resolve.
    loudness: Arc<dyn LoudnessCache>,
    /// Shared with the event thread, which has to prefetch early enough for the engine to
    /// have something to fade into.
    crossfade: Arc<CrossfadeCell>,
    /// Shared with the event thread for the same reason: a sped-up track reaches its end
    /// in less wall-clock time, so the prefetch has to start earlier in track time.
    speed: Arc<SpeedCell>,
    /// The default equalizer plus every output's own profile, as last set by
    /// `PlayerSettings::set_equalizer_profiles`. Shared with the event thread, which
    /// re-resolves against it whenever `EngineEvent::OutputChanged` fires.
    eq_profiles: Arc<EqProfilesCell>,
    /// How much the network side has had to wait, since this player started — shared
    /// with every source the event thread's own loads build. See
    /// [`Player::network_stats`].
    stall: Arc<StallCounters>,
    /// Where a spooled source writes (phase 22a) — host-provided, fixed for the life of
    /// this player, unlike `buffer_ahead` below.
    spool_dir: Arc<PathBuf>,
    /// Shared with the event thread for the same reason as `crossfade`: a load or a
    /// prefetch it drives has to see a setting change as soon as the next one does.
    buffer_ahead: Arc<BufferAheadCell>,
    /// The local track cache (D17/phase 22b) — host-provided, fixed for the life of this
    /// player, unlike `audio_cache_enabled` below. Also implements
    /// [`crate::engine_player::EnginePlayer`]'s own cache diagnostics/clear methods.
    audio_cache: Arc<audio_cache::AudioCache>,
    /// Whether the local track cache is on, shared with the event thread for the same
    /// reason as `buffer_ahead`.
    audio_cache_enabled: Arc<AudioCacheCell>,
    /// Whether autoplay (phase 25/D18) is on, shared with the event thread, which is
    /// the one place that ever reads it (a queue-end trigger). Defaults to on, same as
    /// a fresh install; `PlayerSettings::set_autoplay` is what a saved `false` applies.
    autoplay_enabled: Arc<AutoplayCell>,
    /// The live block/clean/AI-allow rule (D4), read fresh on every `load_queue`,
    /// `restore_queue` and user-queue edit (`queue_ops::Ops`) so an AI track can never
    /// become current on either platform — see [`app_core::CatalogFilter::playable`].
    /// Autoplay/radio candidates are filtered separately, through `deps.filter`
    /// (`events.rs`), since that path never goes through this struct's own methods.
    filter: Arc<FilterState>,
    shutdown: Arc<AtomicBool>,
    events_thread: Option<JoinHandle<()>>,
}

impl EnginePlayer {
    #[allow(clippy::too_many_arguments)]
    pub fn new<F>(
        sink_factory: F,
        resolver: Arc<dyn StreamResolver>,
        reporter: Arc<dyn PlayReporter>,
        background: Arc<dyn BackgroundRuntime>,
        preference: QualityPreference,
        loudness: Arc<dyn LoudnessCache>,
        spool_dir: PathBuf,
        audio_cache: Arc<audio_cache::AudioCache>,
        radio: Arc<dyn RadioSource>,
        filter: Arc<FilterState>,
    ) -> Self
    where
        F: Fn(Option<&str>) -> Box<dyn AudioSink> + Send + 'static,
    {
        Self::with_output_rate_policy(
            sink_factory,
            resolver,
            reporter,
            background,
            preference,
            loudness,
            OutputRatePolicy::default(),
            spool_dir,
            audio_cache,
            radio,
            filter,
        )
    }

    /// As [`EnginePlayer::new`], but choosing how the output sink's rate follows each
    /// track's own rate. The default ([`OutputRatePolicy::Native`]) reopens the device at
    /// every track's native rate, so hi-res plays bit-exact; `Fixed` pins one device rate
    /// and resamples into it, so no rate change ever reopens the device. See the phase 2c
    /// report for the measurement behind that default.
    #[allow(clippy::too_many_arguments)]
    pub fn with_output_rate_policy<F>(
        sink_factory: F,
        resolver: Arc<dyn StreamResolver>,
        reporter: Arc<dyn PlayReporter>,
        background: Arc<dyn BackgroundRuntime>,
        preference: QualityPreference,
        loudness: Arc<dyn LoudnessCache>,
        policy: OutputRatePolicy,
        spool_dir: PathBuf,
        audio_cache: Arc<audio_cache::AudioCache>,
        radio: Arc<dyn RadioSource>,
        filter: Arc<FilterState>,
    ) -> Self
    where
        F: Fn(Option<&str>) -> Box<dyn AudioSink> + Send + 'static,
    {
        let (engine, engine_events) =
            Engine::with_output_rate_policy(sink_factory, to_engine_policy(policy));
        // A freshly built `Engine` always has a live command sender; the fallback (a
        // sender whose lone receiver is immediately dropped, so every `send` fails
        // gracefully rather than panicking) only matters if that invariant ever changes.
        let command_sender = engine
            .command_sender()
            .unwrap_or_else(|| std::sync::mpsc::channel().0);
        let hub = Arc::new(StateHub::default());
        let shutdown = Arc::new(AtomicBool::new(false));
        let preference = Arc::new(QualityCell::new(preference));
        // Off until the settings are applied (`PlayerSettings::set_crossfade`), which is
        // also what the engine itself starts at: a fresh install is gapless.
        let crossfade = Arc::new(CrossfadeCell::default());
        // Normal speed at every launch, deliberately: see `app_core::PlayerState::speed`.
        let speed = Arc::new(SpeedCell::default());
        // Flat, with no output profiles, until `PlayerSettings::set_equalizer_profiles`
        // is called — the same bypass-by-default `EqualizerSettings::flat` already is.
        let eq_profiles = Arc::new(EqProfilesCell::default());
        let stall = Arc::new(StallCounters::default());
        let spool_dir = Arc::new(spool_dir);
        let buffer_ahead = Arc::new(BufferAheadCell::default());
        // Off until the settings are applied (`PlayerSettings::set_audio_cache`), same
        // as `buffer_ahead` above — a fresh install never caches anything (D17).
        let audio_cache_enabled = Arc::new(AudioCacheCell::default());
        // On until `PlayerSettings::set_autoplay` says otherwise — a fresh install
        // keeps playing recommendations when a queue ends (phase 25/D18).
        let autoplay_enabled = Arc::new(AutoplayCell::default());
        let deps = events::Deps {
            resolver: resolver.clone(),
            reporter: reporter.clone(),
            background,
            preference: preference.clone(),
            crossfade: crossfade.clone(),
            speed: speed.clone(),
            loudness: loudness.clone(),
            eq_profiles: eq_profiles.clone(),
            stall: stall.clone(),
            spool_dir: spool_dir.clone(),
            buffer_ahead: buffer_ahead.clone(),
            audio_cache: audio_cache.clone(),
            audio_cache_enabled: audio_cache_enabled.clone(),
            radio: radio.clone(),
            filter: filter.clone(),
            autoplay_enabled: autoplay_enabled.clone(),
        };

        let events_thread = std::thread::spawn({
            let hub = hub.clone();
            let sender = command_sender.clone();
            let shutdown = shutdown.clone();
            move || events::run(engine_events, hub, sender, deps, shutdown)
        });

        Self {
            command_sender,
            engine,
            hub,
            resolver,
            reporter,
            preference,
            loudness,
            crossfade,
            speed,
            eq_profiles,
            stall,
            spool_dir,
            buffer_ahead,
            audio_cache,
            audio_cache_enabled,
            autoplay_enabled,
            filter,
            shutdown,
            events_thread: Some(events_thread),
        }
    }

    fn send(&self, command: Command) -> Result<(), CoreError> {
        self.command_sender
            .send(command)
            .map_err(|_| CoreError::Unavailable("the playback engine is not running".to_string()))
    }

    /// Resolves `app_core::active_equalizer` against `self.eq_profiles` for `current`
    /// and sends only that one curve — the lightweight path, with no sink reopen. Called
    /// from both `set_equalizer_profiles` (the profiles changed) and `set_output_hint`
    /// (the current output changed); `events.rs`'s `EngineEvent::OutputChanged` handler
    /// does the same resolve independently, since it runs on a different thread and has
    /// no `&EnginePlayer` to call this through.
    fn resend_active_equalizer(&self, current: Option<&OutputKey>) -> Result<(), CoreError> {
        let (default, output_equalizers) = self.eq_profiles.get();
        let resolved = app_core::active_equalizer(&default, &output_equalizers, current).clone();
        self.send(equalizer_command(&resolved))
    }

    /// The borrowed bundle every queue edit works through (`queue_ops`).
    fn ops(&self) -> Ops<'_> {
        Ops {
            hub: &self.hub,
            sender: &self.command_sender,
            resolver: self.resolver.as_ref(),
            loudness: self.loudness.as_ref(),
            reporter: self.reporter.as_ref(),
            preference: self.preference.get(),
            deps: self.source_deps(),
            filter: self.filter.current(),
        }
    }

    /// The pieces every stream resolve needs beyond the stream itself — see
    /// [`SourceDeps`].
    fn source_deps(&self) -> SourceDeps<'_> {
        SourceDeps {
            stall: &self.stall,
            spool_dir: &self.spool_dir,
            buffer_ahead: &self.buffer_ahead,
            audio_cache: &self.audio_cache,
            audio_cache_enabled: &self.audio_cache_enabled,
        }
    }

    /// `tracks` with the current filter's AI/block rule applied (D4), and `start_index`
    /// carried across that filtering by the track's id rather than its position — so a
    /// track kept at a different position still becomes current, and a track dropped
    /// by the filter (the one the caller actually pointed at) falls back to the first
    /// surviving track instead of landing on whatever now sits at the old position.
    /// Shared by `load_queue` and `restore_queue`, the two entry points where a context
    /// queue's tracks come from outside the player; `next`/`previous`/shuffle never see
    /// an unfiltered track because they only ever walk what one of these two already
    /// loaded.
    fn playable_from(&self, tracks: Vec<Track>, start_index: usize) -> (Vec<Track>, usize) {
        let filter = self.filter.current();
        let pressed_id = tracks.get(start_index).map(|track| track.id.clone());
        let tracks = filter.playable(tracks);
        let start_index = pressed_id
            .and_then(|id| tracks.iter().position(|track| track.id == id))
            .unwrap_or(0);
        (tracks, start_index)
    }
}

impl Player for EnginePlayer {
    fn load_queue(
        &self,
        tracks: Vec<Track>,
        start_index: usize,
        context: PlayContext,
        context_title: String,
    ) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let seed = queue_ops::seed();
            let (tracks, start_index) = self.playable_from(tracks, start_index);
            let track = self.hub.mutate(|inner| {
                let position = inner.state.position;
                crate::events::finish_current_listen(inner, position, self.reporter.as_ref());
                // `load` keeps the shuffle setting, the repeat mode and the user
                // queue: starting a new album with shuffle on shuffles that album
                // rather than silently turning shuffle off, and a "Play next"/"Add to
                // queue" list survives starting something else (owner decision, phase
                // 34) rather than being tied to the context it was built against.
                inner.queue.load(tracks, start_index, seed);
                inner.context = context;
                inner.context_title = (!context_title.is_empty()).then_some(context_title);
                inner.consecutive_failures = 0;
                inner.prefetch_attempted_for_index = None;
                inner.expecting_gapless_continue = false;
                inner.autoplay_fetch_in_flight = false;
                inner.pending_next = None;
                inner.current_quality_codec = None;
                inner.current_format = None;
                inner.state.error = None;
                inner.state.stream = None;
                inner.queue.current().cloned()
            });

            match track {
                Some(track) => {
                    resolve_and_load(
                        &self.hub,
                        &self.command_sender,
                        self.resolver.as_ref(),
                        self.loudness.as_ref(),
                        self.preference.get(),
                        &self.source_deps(),
                        track,
                    )
                    .await
                }
                None => {
                    self.hub
                        .mutate(|inner| inner.state = PlayerState::default());
                    self.send(Command::Stop)
                }
            }
        })
    }

    fn play(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            if self.hub.read(|inner| inner.queue.current().is_none()) {
                return Err(CoreError::Unavailable("no track queued".to_string()));
            }
            // A queue restored at startup has no stream yet (`restore_queue` resolves
            // nothing, so launching the app costs no network and no TIDAL call). The
            // first Play is where it is actually fetched; `resolve_and_load` sends its
            // own `Play`, so there is nothing more to send after it.
            let pending = self
                .hub
                .read(|inner| inner.needs_load.then(|| inner.queue.current().cloned()))
                .flatten();
            if let Some(track) = pending {
                return resolve_and_load(
                    &self.hub,
                    &self.command_sender,
                    self.resolver.as_ref(),
                    self.loudness.as_ref(),
                    self.preference.get(),
                    &self.source_deps(),
                    track,
                )
                .await;
            }
            self.send(Command::Play)
        })
    }

    fn restore_queue(
        &self,
        tracks: Vec<Track>,
        start_index: usize,
        context: PlayContext,
        context_title: String,
        user_queue: Vec<Track>,
        position: TrackDuration,
    ) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            if tracks.is_empty() {
                return Ok(());
            }
            let (tracks, start_index) = self.playable_from(tracks, start_index);
            if tracks.is_empty() {
                return Ok(());
            }
            let user_queue = self.filter.current().playable(user_queue);
            self.hub.mutate(|inner| {
                inner
                    .queue
                    .restore(tracks, start_index, user_queue, queue_ops::seed());
                inner.context = context;
                inner.context_title = (!context_title.is_empty()).then_some(context_title);
                inner.state.position = position;
                inner.state.status = PlaybackStatus::Paused;
                // Nothing has been resolved or sent to the engine: the first `play()`
                // does that, and until then the queue is only on screen.
                inner.needs_load = true;
            });
            Ok(())
        })
    }

    fn pause(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.send(Command::Pause) })
    }

    fn next(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let track = self.hub.mutate(|inner| {
                // An explicit skip, so `RepeatMode::One` must not replay the same
                // track — see `Queue::skip_next`.
                let next = inner.queue.skip_next().cloned();
                if next.is_some() {
                    let position = inner.state.position;
                    crate::events::finish_current_listen(inner, position, self.reporter.as_ref());
                    inner.expecting_gapless_continue = false;
                    inner.prefetch_attempted_for_index = None;
                }
                next
            });
            match track {
                Some(track) => {
                    resolve_and_load(
                        &self.hub,
                        &self.command_sender,
                        self.resolver.as_ref(),
                        self.loudness.as_ref(),
                        self.preference.get(),
                        &self.source_deps(),
                        track,
                    )
                    .await
                }
                None => Ok(()),
            }
        })
    }

    fn previous(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let restart_in_place = self
                .hub
                .read(|inner| inner.state.position.as_secs() > RESTART_THRESHOLD_SECS);
            if restart_in_place {
                return self.send(Command::Seek(Duration::ZERO));
            }

            let track = self.hub.mutate(|inner| {
                let previous = inner.queue.move_to_previous().cloned();
                if previous.is_some() {
                    let position = inner.state.position;
                    crate::events::finish_current_listen(inner, position, self.reporter.as_ref());
                    inner.expecting_gapless_continue = false;
                    inner.prefetch_attempted_for_index = None;
                }
                previous
            });

            match track {
                Some(track) => {
                    resolve_and_load(
                        &self.hub,
                        &self.command_sender,
                        self.resolver.as_ref(),
                        self.loudness.as_ref(),
                        self.preference.get(),
                        &self.source_deps(),
                        track,
                    )
                    .await
                }
                None => self.send(Command::Seek(Duration::ZERO)),
            }
        })
    }

    fn seek(&self, position: TrackDuration) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            // A seek's jump must never be credited as listened time; the next position
            // tick re-establishes the baseline `credit_listen_time` measures from.
            self.hub.mutate(|inner| inner.last_credit_position = None);
            self.send(Command::Seek(position.as_std()))
        })
    }

    fn set_volume(&self, volume: f32) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let clamped = volume.clamp(0.0, 1.0);
            self.hub.mutate(|inner| inner.state.volume = clamped);
            self.send(Command::SetVolume(clamped))
        })
    }

    fn set_speed(&self, speed: PlaybackSpeed) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            // Three readers, all needed: the state (which is what the player bar's
            // readout and the MPRIS `Rate` property come from), the event thread's
            // prefetch cell, and the engine itself.
            self.hub.mutate(|inner| inner.state.speed = speed);
            self.speed.set(speed);
            self.send(Command::SetSpeed(speed.as_f32()))
        })
    }

    fn enqueue_next(&self, tracks: Vec<Track>) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.ops().enqueue_next(tracks).await })
    }

    fn enqueue_last(&self, tracks: Vec<Track>) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.ops().enqueue_last(tracks).await })
    }

    fn remove_from_queue(&self, index: usize) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.ops().remove(index).await })
    }

    fn move_in_queue(&self, from: usize, to: usize) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.ops().move_in_queue(from, to).await })
    }

    fn clear_queue_after_current(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.ops().clear_after_current().await })
    }

    fn jump_to(&self, index: usize) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.ops().jump_to(index).await })
    }

    fn set_shuffle(&self, mode: ShuffleMode) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.ops().set_shuffle(mode).await })
    }

    fn reshuffle(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.ops().reshuffle().await })
    }

    fn set_repeat(&self, repeat: RepeatMode) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.ops().set_repeat(repeat).await })
    }

    fn clear_user_queue(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.ops().clear_user_queue().await })
    }

    fn remove_from_user_queue(&self, index: usize) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.ops().remove_from_user_queue(index).await })
    }

    fn move_in_user_queue(&self, from: usize, to: usize) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.ops().move_in_user_queue(from, to).await })
    }

    fn jump_to_user_queue(&self, index: usize) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.ops().jump_to_user_queue(index).await })
    }

    fn state(&self) -> PlayerState {
        self.hub.snapshot()
    }

    fn subscribe(&self) -> Receiver<PlayerState> {
        self.hub.subscribe()
    }

    fn set_output_hint(&self, output: Option<OutputInfo>) {
        self.hub
            .mutate(|inner| inner.state.current_output = output.clone());
        // Best-effort, like every other internal command send: a disconnected engine
        // means the app is shutting down, not something this synchronous setter can
        // usefully report.
        let _ = self.resend_active_equalizer(output.as_ref().map(|info| &info.key));
    }

    fn network_stats(&self) -> NetworkStats {
        let stats = self.stall.snapshot();
        NetworkStats {
            stalls: stats.total_stalls,
            waited_ms: stats.total_waited_ms,
        }
    }
}

/// The settings the running player applies live. Each one is a single store or a single
/// non-blocking command send, which is why `PlayerSettings` is a synchronous trait: the
/// settings page can call these straight from a click handler.
impl PlayerSettings for EnginePlayer {
    fn set_quality_preference(&self, preference: QualityPreference) {
        // Read on the next resolve, by both this struct's `Player` methods and the
        // event thread's prefetch — see `QualityCell`.
        self.preference.set(preference);
    }

    fn set_output_device(&self, device: Option<String>) -> Result<(), CoreError> {
        self.send(Command::SetDevice(device))
    }

    fn set_output_rate_policy(&self, policy: OutputRatePolicy) -> Result<(), CoreError> {
        self.send(Command::SetOutputRatePolicy(to_engine_policy(policy)))
    }

    fn set_replay_gain(&self, mode: ReplayGainMode, pre_amp_db: f32) -> Result<(), CoreError> {
        self.send(Command::SetReplayGain(ReplayGainSettings {
            enabled: mode != ReplayGainMode::Off,
            pre_amp_db: app_core::clamp_pre_amp_db(pre_amp_db),
            use_album_gain: mode == ReplayGainMode::Album,
        }))
    }

    fn set_loudness_leveling(
        &self,
        enabled: bool,
        target: LoudnessTarget,
    ) -> Result<(), CoreError> {
        self.send(Command::SetLoudness(LevelingSettings {
            enabled,
            target_lufs: target.lufs(),
        }))
    }

    fn set_equalizer_profiles(
        &self,
        default: EqualizerSettings,
        output_equalizers: BTreeMap<OutputKey, OutputEq>,
    ) -> Result<(), CoreError> {
        self.eq_profiles.set(default, output_equalizers);
        let current = self.hub.read(|inner| {
            inner
                .state
                .current_output
                .as_ref()
                .map(|info| info.key.clone())
        });
        self.resend_active_equalizer(current.as_ref())
    }

    fn set_crossfade(&self, crossfade: CrossfadeSecs) -> Result<(), CoreError> {
        // Two readers, both needed: the engine (which does the overlap) and the event
        // thread's prefetch (which has to hand the engine the next track before the
        // overlap is due to start).
        self.crossfade.set(crossfade);
        self.send(Command::SetCrossfade(crossfade.as_duration()))
    }

    fn set_buffer_ahead(&self, ahead: BufferAhead) {
        // Read on the next resolve, by both this struct's `Player` methods and the
        // event thread's prefetch — see `BufferAheadCell`. Nothing to send the engine:
        // it only picks which source factory the next `Load`/`QueueNext` uses.
        self.buffer_ahead.set(ahead);
    }

    fn set_audio_cache(&self, settings: AudioCacheSettings) {
        // `set_max_bytes` evicts down to the new budget immediately, so lowering the
        // limit in the settings page frees the disk right away rather than at the next
        // promoted track.
        self.audio_cache_enabled.set(settings.enabled);
        self.audio_cache.set_max_bytes(settings.limit.bytes());
        // The desktop diagnostics line for the local track cache (D17/phase 22b) —
        // logged whenever the setting is applied (at startup, and on every change from
        // the settings page), the same checkpoint `docs/audio-buffering.md` already
        // logs a stall at, rather than on a timer nothing else here runs.
        tracing::info!(
            enabled = settings.enabled,
            limit_bytes = settings.limit.bytes(),
            usage_bytes = self.audio_cache.usage_bytes(),
            entries = self.audio_cache.entry_count(),
            hits = self.audio_cache.hits(),
            misses = self.audio_cache.misses(),
            "local track cache"
        );
    }

    fn audio_cache_usage_bytes(&self) -> u64 {
        self.audio_cache.usage_bytes()
    }

    fn audio_cache_entry_count(&self) -> usize {
        self.audio_cache.entry_count()
    }

    fn audio_cache_hits(&self) -> u64 {
        self.audio_cache.hits()
    }

    fn audio_cache_misses(&self) -> u64 {
        self.audio_cache.misses()
    }

    fn clear_audio_cache(&self) -> Result<(), CoreError> {
        self.audio_cache
            .clear()
            .map_err(|err| CoreError::Other(err.to_string()))
    }

    fn clear_spool(&self) -> Result<(), CoreError> {
        audio_engine::source::wipe_spool_dir(&self.spool_dir);
        Ok(())
    }

    fn set_autoplay(&self, enabled: bool) {
        // Read on the next `TrackStarted` by the event thread — see `AutoplayCell`.
        // Nothing to send the engine: it only gates whether that thread ever kicks off
        // a fetch.
        self.autoplay_enabled.set(enabled);
    }
}

/// `app_core`'s persisted output-rate policy -> the engine's own. The two enums are
/// deliberately separate so `audio-engine` stays free of an `app-core` dependency, the
/// same arrangement `source_factory::to_engine_gain` already has for ReplayGain tags.
pub(crate) fn to_engine_policy(policy: OutputRatePolicy) -> EngineRatePolicy {
    match policy {
        OutputRatePolicy::Native => EngineRatePolicy::Native,
        OutputRatePolicy::Fixed(rate) => EngineRatePolicy::Fixed(rate),
    }
}

impl Drop for EnginePlayer {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if let Some(handle) = self.events_thread.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::atomic::AtomicU32;
    use std::time::Instant;

    use app_core::{
        AlbumId, ArtistId, PlaybackStatus, Quality, ResolvedStream, StreamSource, TrackId,
    };
    use audio_engine::error::SinkError;
    use audio_engine::sink::{NullSink, WavSink};

    use super::*;

    fn fixture_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "playback-engine-player-{}-{name}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A fresh spool directory for a single player, so DASH fixtures (the only sources
    /// these tests build that `BufferAhead::Long` — the default — actually spools; a
    /// `file://` fixture never is, see `source_factory::build_source`) never race each
    /// other's spool files across parallel tests.
    fn unique_spool_dir() -> std::path::PathBuf {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "playback-engine-player-spool-{}-{id}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn cleanup(dir: &std::path::Path) {
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A fresh, off-by-default local track cache for a single player — these tests
    /// never turn it on, so this only exists to give the constructor somewhere to put
    /// an index file that will not collide with another parallel test's.
    fn unique_audio_cache() -> Arc<audio_cache::AudioCache> {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "playback-engine-player-audio-cache-{}-{id}",
            std::process::id()
        ));
        Arc::new(audio_cache::AudioCache::open(dir, 0))
    }

    fn write_fixture(path: &std::path::Path, seconds: f32, frequency: f32) {
        write_fixture_at(path, seconds, frequency, 44_100);
    }

    fn write_fixture_at(path: &std::path::Path, seconds: f32, frequency: f32, sample_rate: u32) {
        let frames = (seconds * sample_rate as f32) as usize;
        let samples: Vec<f32> = (0..frames)
            .map(|i| {
                (std::f32::consts::TAU * frequency * i as f32 / sample_rate as f32).sin() * 0.3
            })
            .collect();
        let mut sink = WavSink::new(path);
        sink.open(sample_rate, 1).unwrap();
        sink.write(&samples).unwrap();
        sink.close();
    }

    fn track(id: &str, duration_secs: u64) -> Track {
        Track {
            meta: Default::default(),
            id: TrackId::new(id),
            title: id.to_string(),
            artist_id: ArtistId::new("a1"),
            artist_name: "Artist".to_string(),
            album_id: AlbumId::new("al1"),
            album_title: "Album".to_string(),
            track_number: 1,
            disc_number: 1,
            duration: TrackDuration::from_secs(duration_secs),
            quality: Quality::Lossless,
            explicit: false,
            ai: false,
            cover: None,
        }
    }

    /// Resolves to a fixture registered with `with_fixture` (a `file://` WAV) or
    /// `with_dash` (the committed DASH set over `dash_fixture`'s loopback server), or
    /// `CoreError` for anything else (standing in for a geo-blocked/unavailable track).
    /// Records every id it was asked for, so a test can tell *which* track a prefetch
    /// went for — which is how the queue-edit tests below see a prefetch being redone.
    #[derive(Default)]
    struct FixtureResolver {
        fixtures: HashMap<String, (StreamSource, Option<u32>)>,
        resolved: Arc<std::sync::Mutex<Vec<String>>>,
    }

    impl FixtureResolver {
        fn with_fixture(self, id: &str, path: &std::path::Path) -> Self {
            self.with_fixture_at(id, path, 44_100)
        }

        fn with_fixture_at(mut self, id: &str, path: &std::path::Path, sample_rate: u32) -> Self {
            self.fixtures.insert(
                id.to_string(),
                (
                    StreamSource::Url(format!("file://{}", path.display())),
                    Some(sample_rate),
                ),
            );
            self
        }

        fn with_dash(mut self, id: &str, stream: app_core::DashStream) -> Self {
            let sample_rate = stream.sample_rate;
            self.fixtures
                .insert(id.to_string(), (StreamSource::Dash(stream), sample_rate));
            self
        }

        fn resolved_log(&self) -> Arc<std::sync::Mutex<Vec<String>>> {
            self.resolved.clone()
        }
    }

    fn logged(log: &std::sync::Mutex<Vec<String>>) -> Vec<String> {
        match log.lock() {
            Ok(guard) => guard.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    /// Waits until `server` has answered at least one request and returns the count —
    /// i.e. until a `DashSource` pointed at it has really started fetching.
    fn wait_for_requests(
        server: &crate::dash_fixture::DashFixtureServer,
        timeout: Duration,
    ) -> usize {
        let deadline = Instant::now() + timeout;
        loop {
            let count = server.request_count();
            if count > 0 || Instant::now() >= deadline {
                return count;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Waits until `server`'s request count has stopped changing for a short quiet
    /// period and returns it — i.e. until whatever was fetching from it (including one
    /// that is being cancelled right now, with requests from before the cancellation
    /// still landing) has genuinely stopped, rather than snapshotting a count that is
    /// still mid-flight and racing a false "it never stopped" failure.
    fn wait_for_requests_to_settle(
        server: &crate::dash_fixture::DashFixtureServer,
        timeout: Duration,
    ) -> usize {
        const QUIET: Duration = Duration::from_millis(250);
        let deadline = Instant::now() + timeout;
        let mut last = server.request_count();
        let mut quiet_since = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(20));
            let current = server.request_count();
            if current != last {
                last = current;
                quiet_since = Instant::now();
            } else if quiet_since.elapsed() >= QUIET || Instant::now() >= deadline {
                return last;
            }
        }
    }

    fn wait_for_resolve(log: &std::sync::Mutex<Vec<String>>, id: &str, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            if logged(log).iter().any(|seen| seen == id) {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    impl StreamResolver for FixtureResolver {
        fn resolve(
            &self,
            track: TrackId,
            _preference: QualityPreference,
        ) -> BoxFuture<'_, Result<ResolvedStream, CoreError>> {
            match self.resolved.lock() {
                Ok(mut log) => log.push(track.as_str().to_string()),
                Err(poisoned) => poisoned.into_inner().push(track.as_str().to_string()),
            }
            let result = match self.fixtures.get(track.as_str()) {
                Some((source, sample_rate)) => Ok(ResolvedStream {
                    source: source.clone(),
                    quality: Quality::Lossless,
                    codec: "pcm_s16le".to_string(),
                    sample_rate: *sample_rate,
                    bit_depth: Some(16),
                    replay_gain: None,
                }),
                None => Err(CoreError::Unavailable(format!(
                    "no fixture registered for {track}"
                ))),
            };
            Box::pin(async move { result })
        }
    }

    /// Counts `open()` calls (so a test can tell whether a gapless boundary reopened the
    /// sink) and throttles `write()` to real-time pace — `NullSink`'s own `write` returns
    /// instantly with no backpressure, which would let a short fixture race through
    /// decode+write far faster than the engine's ~250ms position-tick interval, so no
    /// `Position` event (and therefore no prefetch trigger) would ever fire before
    /// `TrackEnded`. A real device naturally paces this through backpressure; this sink
    /// stands in for that.
    #[derive(Clone, Default)]
    struct PacedSink {
        opens: Arc<AtomicU32>,
        /// Every rate the sink was opened at, in order — what tells a
        /// `OutputRatePolicy::Fixed` run apart from a `Native` one.
        opened_rates: Arc<std::sync::Mutex<Vec<u32>>>,
        sample_rate: u32,
    }

    impl AudioSink for PacedSink {
        fn open(&mut self, sample_rate: u32, _channels: u16) -> Result<(), SinkError> {
            self.opens.fetch_add(1, Ordering::SeqCst);
            self.opened_rates
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(sample_rate);
            self.sample_rate = sample_rate;
            Ok(())
        }

        fn write(&mut self, samples: &[f32]) -> Result<usize, SinkError> {
            if self.sample_rate > 0 {
                std::thread::sleep(Duration::from_secs_f64(
                    samples.len() as f64 / self.sample_rate as f64,
                ));
            }
            Ok(samples.len())
        }

        fn latency(&self) -> Duration {
            Duration::ZERO
        }

        fn close(&mut self) {}
    }

    fn wait_until(
        player: &EnginePlayer,
        timeout: Duration,
        mut predicate: impl FnMut(&PlayerState) -> bool,
    ) -> PlayerState {
        let deadline = Instant::now() + timeout;
        loop {
            let state = player.state();
            if predicate(&state) || Instant::now() >= deadline {
                return state;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn player_with(
        sink_factory: impl Fn(Option<&str>) -> Box<dyn AudioSink> + Send + 'static,
        resolver: FixtureResolver,
    ) -> EnginePlayer {
        player_with_filter(sink_factory, resolver, Arc::new(FilterState::default()))
    }

    /// As `player_with`, but with the given `FilterState` — the handle `filter`'s own
    /// AI-track tests keep so they can change what is allowed after the player has
    /// already been built (`filter.set(...)`), the same way a live settings change
    /// would.
    fn player_with_filter(
        sink_factory: impl Fn(Option<&str>) -> Box<dyn AudioSink> + Send + 'static,
        resolver: FixtureResolver,
        filter: Arc<FilterState>,
    ) -> EnginePlayer {
        EnginePlayer::new(
            sink_factory,
            Arc::new(resolver),
            Arc::new(app_fakes::NoopPlayReporter),
            Arc::new(app_fakes::ImmediateRuntime),
            QualityPreference::Max,
            Arc::new(app_core::NoLoudnessCache),
            unique_spool_dir(),
            unique_audio_cache(),
            Arc::new(app_fakes::FakeRadio::new()),
            filter,
        )
    }

    /// As `player_with`, but built on a spool directory the caller already knows, so a
    /// test can plant a leftover `.spool` file in it and check `clear_spool` wipes it.
    fn player_with_spool_dir(
        sink_factory: impl Fn(Option<&str>) -> Box<dyn AudioSink> + Send + 'static,
        resolver: FixtureResolver,
        spool_dir: std::path::PathBuf,
    ) -> EnginePlayer {
        EnginePlayer::new(
            sink_factory,
            Arc::new(resolver),
            Arc::new(app_fakes::NoopPlayReporter),
            Arc::new(app_fakes::ImmediateRuntime),
            QualityPreference::Max,
            Arc::new(app_core::NoLoudnessCache),
            spool_dir,
            unique_audio_cache(),
            Arc::new(app_fakes::FakeRadio::new()),
            Arc::new(FilterState::default()),
        )
    }

    /// F-26: sign-out must not leave a spooled (buffer-ahead) track behind for the
    /// next account to find at the next launch's `wipe_spool_dir`.
    #[test]
    fn clear_spool_wipes_a_leftover_spool_file() {
        let dir = unique_spool_dir();
        std::fs::write(dir.join("leftover.spool"), b"partial download").unwrap();

        let player = player_with_spool_dir(
            |_| Box::new(NullSink::new()) as Box<dyn AudioSink>,
            FixtureResolver::default(),
            dir.clone(),
        );

        player.clear_spool().unwrap();

        assert!(!dir.join("leftover.spool").exists());
        cleanup(&dir);
    }

    /// As `player_with`, but with a loudness cache the test can look into — the only
    /// place in the app that ever writes one is the event thread this player starts.
    fn player_with_cache(
        sink_factory: impl Fn(Option<&str>) -> Box<dyn AudioSink> + Send + 'static,
        resolver: FixtureResolver,
        loudness: Arc<dyn app_core::LoudnessCache>,
    ) -> EnginePlayer {
        EnginePlayer::new(
            sink_factory,
            Arc::new(resolver),
            Arc::new(app_fakes::NoopPlayReporter),
            Arc::new(app_fakes::ImmediateRuntime),
            QualityPreference::Max,
            loudness,
            unique_spool_dir(),
            unique_audio_cache(),
            Arc::new(app_fakes::FakeRadio::new()),
            Arc::new(app_core::FilterState::new(
                app_core::CatalogFilter::default(),
            )),
        )
    }

    fn player_with_policy(
        sink_factory: impl Fn(Option<&str>) -> Box<dyn AudioSink> + Send + 'static,
        resolver: FixtureResolver,
        policy: OutputRatePolicy,
    ) -> EnginePlayer {
        EnginePlayer::with_output_rate_policy(
            sink_factory,
            Arc::new(resolver),
            Arc::new(app_fakes::NoopPlayReporter),
            Arc::new(app_fakes::ImmediateRuntime),
            QualityPreference::Max,
            Arc::new(app_core::NoLoudnessCache),
            policy,
            unique_spool_dir(),
            unique_audio_cache(),
            Arc::new(app_fakes::FakeRadio::new()),
            Arc::new(app_core::FilterState::new(
                app_core::CatalogFilter::default(),
            )),
        )
    }

    /// As `player_with`, but with a radio source the test controls (a success/failure
    /// `app_fakes::FakeRadio::with_sim`) — what the autoplay (phase 25/D18) tests need.
    fn player_with_radio(
        sink_factory: impl Fn(Option<&str>) -> Box<dyn AudioSink> + Send + 'static,
        resolver: FixtureResolver,
        radio: Arc<dyn app_core::RadioSource>,
    ) -> EnginePlayer {
        EnginePlayer::new(
            sink_factory,
            Arc::new(resolver),
            Arc::new(app_fakes::NoopPlayReporter),
            Arc::new(app_fakes::ImmediateRuntime),
            QualityPreference::Max,
            Arc::new(app_core::NoLoudnessCache),
            unique_spool_dir(),
            unique_audio_cache(),
            radio,
            Arc::new(app_core::FilterState::new(
                app_core::CatalogFilter::default(),
            )),
        )
    }

    /// Every distinct sample rate the player reported through `PlayerState.stream`, in
    /// order — i.e. the engine's `FormatChanged` events as the UI sees them.
    fn reported_rates(states: &Receiver<PlayerState>) -> Vec<u32> {
        let mut rates: Vec<u32> = Vec::new();
        while let Ok(state) = states.try_recv() {
            if let Some(rate) = state.stream.as_ref().and_then(|s| s.sample_rate)
                && rates.last() != Some(&rate)
            {
                rates.push(rate);
            }
        }
        rates
    }

    /// Three one-second tracks at 44.1, 96 and 48 kHz, played as one queue.
    fn rate_change_queue(dir: &std::path::Path) -> FixtureResolver {
        let a = dir.join("a-44100.wav");
        let b = dir.join("b-96000.wav");
        let c = dir.join("c-48000.wav");
        write_fixture_at(&a, 1.0, 440.0, 44_100);
        write_fixture_at(&b, 1.0, 660.0, 96_000);
        write_fixture_at(&c, 1.0, 880.0, 48_000);
        FixtureResolver::default()
            .with_fixture_at("t1", &a, 44_100)
            .with_fixture_at("t2", &b, 96_000)
            .with_fixture_at("t3", &c, 48_000)
    }

    /// Both readers of the setting have to see it: the engine (through the command
    /// channel, which is what performs the overlap) and the event thread's prefetch cell
    /// (which is what gets the engine a track to overlap *with* in time).
    #[test]
    fn setting_the_crossfade_reaches_the_engine_and_the_prefetch() {
        let player = player_with(
            |_| Box::new(PacedSink::default()),
            FixtureResolver::default(),
        );
        assert_eq!(player.crossfade.get(), CrossfadeSecs::OFF);

        player.set_crossfade(CrossfadeSecs::new(8)).unwrap();
        assert_eq!(player.crossfade.get(), CrossfadeSecs::new(8));

        player.set_crossfade(CrossfadeSecs::OFF).unwrap();
        assert_eq!(player.crossfade.get(), CrossfadeSecs::OFF);
    }

    /// The equalizer has no cell to keep in step — the engine is its only reader — so what
    /// there is to prove here is that the setter reaches a live engine without erroring,
    /// at every shape of curve the settings page can hand it. What the engine then *does*
    /// with the curve is `audio_engine::engine::tests::equalizer`'s business.
    #[test]
    fn setting_the_equalizer_reaches_a_running_engine() {
        let player = player_with(
            |_| Box::new(PacedSink::default()),
            FixtureResolver::default(),
        );
        let peak = app_core::EqPoint::new(app_core::BandKind::Peak, 1_000.0, 6.0, 1.41, true);
        let low_pass =
            app_core::EqPoint::new(app_core::BandKind::LowPass, 8_000.0, 0.0, 0.707, true);
        for equalizer in [
            app_core::EqualizerSettings::flat(),
            app_core::EqualizerSettings::flat().with_preset(app_core::EqPreset::Rock),
            app_core::EqualizerSettings::flat().with_point_updated(0, peak),
            app_core::EqualizerSettings::flat()
                .with_point_updated(0, low_pass)
                .with_preamp_db(-3.0),
            app_core::EqualizerSettings::flat().with_preset(app_core::EqPreset::Flat),
        ] {
            assert!(
                player
                    .set_equalizer_profiles(equalizer.clone(), Default::default())
                    .is_ok(),
                "{equalizer:?}"
            );
        }
    }

    /// An output with its own profile gets that curve, not the default — and switching
    /// the hint to an output with no profile falls back to the default again. No engine
    /// assertion beyond "no error": the resolution itself is `app_core`'s
    /// `active_equalizer` test, already covered there.
    #[test]
    fn set_output_hint_resolves_to_that_outputs_own_profile() {
        let player = player_with(
            |_| Box::new(PacedSink::default()),
            FixtureResolver::default(),
        );
        let default = app_core::EqualizerSettings::flat();
        let key = app_core::OutputKey::new("car");
        let mut profiles = std::collections::BTreeMap::new();
        profiles.insert(
            key.clone(),
            app_core::OutputEq {
                settings: app_core::EqualizerSettings::flat().with_preamp_db(-4.0),
                ..app_core::OutputEq::default()
            },
        );
        player.set_equalizer_profiles(default, profiles).unwrap();

        player.set_output_hint(Some(app_core::OutputInfo::new(
            key.clone(),
            "My Car",
            app_core::OutputKind::Car,
        )));
        assert_eq!(
            player.state().current_output.map(|info| info.key),
            Some(key)
        );

        player.set_output_hint(None);
        assert_eq!(player.state().current_output, None);
    }

    /// Switching from one output with its own profile to a second, different one applies
    /// that second curve in turn ("profile A then B") — and neither switch reopens the
    /// sink: both `set_output_hint` and the `OutputChanged` event path only ever send
    /// `SetEqualizer`, the lightweight no-click path.
    #[test]
    fn switching_between_two_outputs_profiles_applies_each_without_reopening_the_sink() {
        let dir = fixture_dir("eq-profile-switch");
        let path = dir.join("a.wav");
        write_fixture(&path, 3.0, 440.0);

        let sink = PacedSink::default();
        let opens = sink.opens.clone();
        let player = player_with(
            move |_| Box::new(sink.clone()) as Box<dyn AudioSink>,
            FixtureResolver::default().with_fixture("t1", &path),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 3)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        wait_until(&player, Duration::from_secs(3), |s| {
            s.status == PlaybackStatus::Playing
        });
        let opened_before = opens.load(Ordering::SeqCst);

        let car = app_core::OutputKey::new("car");
        let headphones = app_core::OutputKey::new("headphones");
        let mut profiles = std::collections::BTreeMap::new();
        profiles.insert(
            car.clone(),
            app_core::OutputEq {
                settings: app_core::EqualizerSettings::flat().with_preamp_db(-4.0),
                ..app_core::OutputEq::default()
            },
        );
        profiles.insert(
            headphones.clone(),
            app_core::OutputEq {
                settings: app_core::EqualizerSettings::flat().with_preamp_db(2.0),
                ..app_core::OutputEq::default()
            },
        );
        player
            .set_equalizer_profiles(app_core::EqualizerSettings::flat(), profiles)
            .unwrap();

        player.set_output_hint(Some(app_core::OutputInfo::new(
            car.clone(),
            "Car",
            app_core::OutputKind::Car,
        )));
        assert_eq!(
            player.state().current_output.map(|info| info.key),
            Some(car)
        );

        player.set_output_hint(Some(app_core::OutputInfo::new(
            headphones.clone(),
            "Headphones",
            app_core::OutputKind::Wired,
        )));
        assert_eq!(
            player.state().current_output.map(|info| info.key),
            Some(headphones)
        );

        assert_eq!(
            opens.load(Ordering::SeqCst),
            opened_before,
            "an output switch must only resend SetEqualizer, never reopen the sink"
        );

        cleanup(&dir);
    }

    /// Both readers of the speed, plus the state the UI and MPRIS see: the cell the
    /// prefetch reads and the `PlayerState` the player bar renders from.
    #[test]
    fn setting_the_speed_reaches_the_prefetch_cell_and_the_player_state() {
        let player = player_with(
            |_| Box::new(PacedSink::default()),
            FixtureResolver::default(),
        );
        assert_eq!(
            player.speed.get(),
            app_core::PlaybackSpeed::NORMAL,
            "every launch starts at normal speed"
        );
        assert_eq!(player.state().speed, app_core::PlaybackSpeed::NORMAL);

        for speed in app_core::PlaybackSpeed::PRESETS {
            pollster::block_on(player.set_speed(speed)).unwrap();
            assert_eq!(player.speed.get(), speed, "{}", speed.label());
            assert_eq!(player.state().speed, speed, "{}", speed.label());
        }
    }

    /// The whole path, through a real engine: a track played at 2x reaches the end of the
    /// queue in roughly half the wall-clock time, while the position it reports on the way
    /// is the track's own.
    #[test]
    fn a_track_played_at_double_speed_finishes_in_half_the_time() {
        let dir = fixture_dir("speed-double");
        let path = dir.join("a.wav");
        write_fixture(&path, 4.0, 440.0);

        let mut elapsed = Vec::new();
        for speed in [
            app_core::PlaybackSpeed::NORMAL,
            app_core::PlaybackSpeed::MAX,
        ] {
            let sink = PacedSink::default();
            let player = player_with(
                move |_| Box::new(sink.clone()) as Box<dyn AudioSink>,
                FixtureResolver::default().with_fixture("t1", &path),
            );
            pollster::block_on(player.set_speed(speed)).unwrap();
            // Subscribed before the queue starts: the queue ending clears
            // `PlayerState.position` back to zero (the empty-player state, D26), so
            // whether the track actually reached close to its own end has to be read
            // off the snapshots played *through*, not the final one.
            let snapshots = player.subscribe();
            let started = Instant::now();
            pollster::block_on(player.load_queue(
                vec![track("t1", 4)],
                0,
                PlayContext::None,
                String::new(),
            ))
            .unwrap();
            let state = wait_until(&player, Duration::from_secs(15), |s| {
                // Not just `status == Stopped`: that is also true before playback has
                // even started. `queue_index` going back to `None` is what marks the
                // queue as genuinely finished (D26's empty state), the moment at which
                // `status` settles on `Stopped` for good too.
                s.status == PlaybackStatus::Stopped && s.queue_index.is_none()
            });
            elapsed.push(started.elapsed());
            let max_position = std::iter::from_fn(|| snapshots.try_recv().ok())
                .map(|s| s.position.as_secs())
                .max()
                .unwrap_or(0);
            assert_eq!(
                state.speed, speed,
                "the speed stays visible in the state while it plays"
            );
            assert!(
                max_position >= 3,
                "at {} the position should have reached the track's own 4 s, got {:?}",
                speed.label(),
                max_position
            );
        }

        let (normal, double) = (elapsed[0], elapsed[1]);
        // 0.85, not literally 0.5: each run pays the same roughly-fixed scheduling/lock
        // overhead on top of its own realtime-paced writes, and that overhead eats a
        // proportionally bigger share of the shorter (2x) run's budget — tight enough to
        // still catch "speed was not actually applied" (ratio ~1.0), loose enough to
        // survive a loaded test machine.
        assert!(
            double < normal.mul_f32(0.85),
            "2x should take appreciably less wall-clock time: {double:?} vs {normal:?}"
        );

        cleanup(&dir);
    }

    /// `network_stats` has to read back whatever the shared counter already holds — the
    /// half of the plumbing that is this crate's own (the counting itself is
    /// `audio_engine::source::stall`'s, proven there with real slow servers).
    #[test]
    fn network_stats_reports_the_shared_counters_snapshot() {
        let player = player_with(
            |_| Box::new(PacedSink::default()),
            FixtureResolver::default(),
        );
        assert_eq!(player.network_stats(), app_core::NetworkStats::default());

        player.stall.record_stall(Duration::from_millis(250));
        player.stall.record_stall(Duration::from_millis(100));

        let stats = player.network_stats();
        assert_eq!(stats.stalls, 2);
        assert_eq!(stats.waited_ms, 350);
    }

    #[test]
    fn load_queue_then_play_starts_the_first_track() {
        let dir = fixture_dir("load-play");
        let path = dir.join("a.wav");
        write_fixture(&path, 2.0, 440.0);

        let player = player_with(
            |_| Box::new(PacedSink::default()) as Box<dyn AudioSink>,
            FixtureResolver::default().with_fixture("t1", &path),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 2)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        let state = wait_until(&player, Duration::from_secs(3), |s| {
            s.status == PlaybackStatus::Playing
        });
        assert_eq!(state.status, PlaybackStatus::Playing);
        assert_eq!(state.queue_index, Some(0));

        cleanup(&dir);
    }

    fn ai_track(id: &str, duration_secs: u64) -> Track {
        let mut track = track(id, duration_secs);
        track.ai = true;
        track
    }

    /// AI tracks off (D4's default) as a ready-made `FilterState` for `player_with_filter`.
    fn ai_off() -> Arc<FilterState> {
        Arc::new(FilterState::new(app_core::CatalogFilter {
            allow_ai: false,
            ..app_core::CatalogFilter::default()
        }))
    }

    /// D-2: clicking the AI track itself must not make it current — the player falls
    /// back to the first track the filter still allows, the same remap
    /// `dunlin_core::Core::play` already does above the Android facade (see
    /// `EnginePlayer::playable_from`). No fixture is registered for either track: the
    /// resolve is left to fail, which only sets `state.error` (`load.rs::fail`) — what
    /// matters here is decided before that, in the `queue.load` the resolve follows.
    #[test]
    fn an_ai_track_clicked_directly_never_becomes_current_while_ai_is_off() {
        let player = player_with_filter(
            |_| Box::new(NullSink::new()) as Box<dyn AudioSink>,
            FixtureResolver::default(),
            ai_off(),
        );

        let _ = pollster::block_on(player.load_queue(
            vec![ai_track("t1", 2), track("t2", 2)],
            0,
            PlayContext::None,
            String::new(),
        ));

        let state = player.state();
        assert_eq!(
            state.queue,
            vec![track("t2", 2)],
            "the AI track never enters the queue at all"
        );
        assert_eq!(
            state.current_track(),
            Some(&track("t2", 2)),
            "playback falls back to the first track the filter allows"
        );
    }

    /// An AI track ahead of the one actually clicked must not shift which track starts:
    /// the remap in `EnginePlayer::playable_from` is by id, not by position.
    #[test]
    fn an_ai_track_ahead_of_the_clicked_track_does_not_shift_it() {
        let player = player_with_filter(
            |_| Box::new(NullSink::new()) as Box<dyn AudioSink>,
            FixtureResolver::default(),
            ai_off(),
        );

        let _ = pollster::block_on(player.load_queue(
            vec![track("t1", 2), ai_track("t2", 2), track("t3", 2)],
            2,
            PlayContext::None,
            String::new(),
        ));

        let state = player.state();
        assert_eq!(state.queue, vec![track("t1", 2), track("t3", 2)]);
        assert_eq!(
            state.queue_index,
            Some(1),
            "t3 kept its identity, not its old position"
        );
        assert_eq!(state.current_track(), Some(&track("t3", 2)));
    }

    /// "Play next"/"Add to queue" must honour D4 too — the player is the one place
    /// both desktop (a direct call) and Android (behind the facade's own, redundant
    /// check) end up, so filtering here is what makes the rule shared.
    #[test]
    fn enqueue_next_drops_only_the_ai_tracks_when_they_are_not_allowed() {
        let player = player_with_filter(
            |_| Box::new(NullSink::new()) as Box<dyn AudioSink>,
            FixtureResolver::default(),
            ai_off(),
        );
        let _ = pollster::block_on(player.load_queue(
            vec![track("t1", 2)],
            0,
            PlayContext::None,
            String::new(),
        ));

        pollster::block_on(player.enqueue_next(vec![ai_track("ai1", 2), track("t2", 2)])).unwrap();

        let state = player.state();
        assert_eq!(
            state.user_queue,
            vec![track("t2", 2)],
            "the AI track is dropped, the human one still queues next"
        );
    }

    /// A session saved while AI tracks were allowed, restored after they were turned
    /// off, must not hand either queue an AI track to play — not the context, not the
    /// user queue it was interrupted by.
    #[test]
    fn restore_queue_drops_ai_tracks_from_both_queues() {
        let player = player_with_filter(
            |_| Box::new(NullSink::new()) as Box<dyn AudioSink>,
            FixtureResolver::default(),
            ai_off(),
        );

        pollster::block_on(player.restore_queue(
            vec![ai_track("t1", 2), track("t2", 2)],
            0,
            PlayContext::None,
            String::new(),
            vec![ai_track("ai-next", 2)],
            TrackDuration::ZERO,
        ))
        .unwrap();

        let state = player.state();
        assert_eq!(state.queue, vec![track("t2", 2)]);
        assert!(state.user_queue.is_empty());
        assert_eq!(state.current_track(), Some(&track("t2", 2)));
    }

    /// The whole loudness round trip through the real player: leveling on, an untagged
    /// track plays to its end, and what the engine measured lands in the cache under
    /// that track's id — which is what makes the *next* play of it a levelled one.
    #[test]
    fn a_track_played_to_its_end_is_measured_into_the_loudness_cache() {
        let dir = fixture_dir("loudness-measured");
        let path = dir.join("a.wav");
        // The fixture is a mono 440 Hz sine at 0.3 peak. Mean square 0.045, so
        // -0.691 + 10·log10(0.045) = -14.16 LUFS, plus the K-weighting's gain at 440 Hz
        // (about +0.01 dB — the curve's +0.69 dB only applies at 1 kHz, which is what
        // the -0.691 offset is calibrated against).
        write_fixture(&path, 2.0, 440.0);

        let cache = Arc::new(app_loudness::MemoryCache::new());
        let player = player_with_cache(
            |_| Box::new(NullSink::new()) as Box<dyn AudioSink>,
            FixtureResolver::default().with_fixture("t1", &path),
            cache.clone(),
        );
        player
            .set_loudness_leveling(true, app_core::LoudnessTarget::DEFAULT)
            .unwrap();

        pollster::block_on(player.load_queue(
            vec![track("t1", 2)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();

        let track_id = TrackId::new("t1");
        let deadline = Instant::now() + Duration::from_secs(10);
        while cache.get(&track_id).is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        let measured = cache
            .get(&track_id)
            .expect("the track should have been measured as it played");
        assert!(
            (measured.integrated_lufs + 14.15).abs() < 0.2,
            "measured {} LUFS",
            measured.integrated_lufs
        );
        assert!((measured.peak - 0.3).abs() < 0.01, "peak {}", measured.peak);

        cleanup(&dir);
    }

    /// Nothing is measured while leveling is off, so the cache of someone who never turns
    /// the feature on stays empty.
    #[test]
    fn nothing_is_measured_while_leveling_is_off() {
        let dir = fixture_dir("loudness-off");
        let path = dir.join("a.wav");
        write_fixture(&path, 1.0, 440.0);

        let cache = Arc::new(app_loudness::MemoryCache::new());
        let player = player_with_cache(
            |_| Box::new(NullSink::new()) as Box<dyn AudioSink>,
            FixtureResolver::default().with_fixture("t1", &path),
            cache.clone(),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 1)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        wait_until(&player, Duration::from_secs(5), |state| {
            state.status == PlaybackStatus::Stopped && state.position.as_secs() > 0
        });
        assert!(cache.is_empty(), "nothing should have been measured");

        cleanup(&dir);
    }

    /// D26: a queue that ends naturally (repeat off, no user queue, nothing to wrap
    /// to) must not go on showing the track that just finished — the player bar and
    /// the now-playing page read `current_track()`/`queue_index` as "nothing loaded",
    /// not "the last thing that happened to play".
    #[test]
    fn a_queue_that_ends_naturally_goes_back_to_the_empty_state() {
        let dir = fixture_dir("ends-naturally-empty");
        let path = dir.join("a.wav");
        write_fixture(&path, 1.0, 440.0);

        let player = player_with(
            |_| Box::new(NullSink::new()) as Box<dyn AudioSink>,
            FixtureResolver::default().with_fixture("t1", &path),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 1)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        let state = wait_until(&player, Duration::from_secs(5), |state| {
            // Not just `status == Stopped`: that is also true before playback has
            // even started. `queue_index` is what tells the two apart.
            state.status == PlaybackStatus::Stopped && state.queue_index.is_none()
        });
        assert!(state.queue.is_empty());
        assert_eq!(state.queue_index, None);
        assert_eq!(state.current_track(), None);
        assert_eq!(state.position, TrackDuration::ZERO);
        assert_eq!(state.stream, None);
        assert_eq!(state.context, PlayContext::None);

        cleanup(&dir);
    }

    /// D26: when every automatic retry after a natural end fails to resolve (the
    /// `load::load_with_retry` cascade gives up after `MAX_CONSECUTIVE_FAILURES`), the
    /// player must land on the same empty state as a clean end — not on the last track
    /// it tried and failed. The error that explains why is kept, so the player bar's
    /// dismissible error line still has something to show.
    #[test]
    fn giving_up_after_repeated_resolve_failures_also_empties_the_state() {
        let dir = fixture_dir("gives-up-empty");
        let path = dir.join("a.wav");
        write_fixture(&path, 1.0, 440.0);

        let player = player_with(
            |_| Box::new(NullSink::new()) as Box<dyn AudioSink>,
            // "t2"/"t3"/"t4" are deliberately left unregistered, standing in for
            // tracks that fail to resolve (geo-blocked/unavailable/subscription) —
            // three in a row is `load::MAX_CONSECUTIVE_FAILURES`.
            FixtureResolver::default().with_fixture("t1", &path),
        );

        pollster::block_on(player.load_queue(
            vec![
                track("t1", 1),
                track("t2", 1),
                track("t3", 1),
                track("t4", 1),
            ],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        let state = wait_until(&player, Duration::from_secs(5), |state| {
            state.status == PlaybackStatus::Stopped && state.error.is_some()
        });
        assert!(state.queue.is_empty());
        assert_eq!(state.queue_index, None);
        assert_eq!(state.current_track(), None);
        assert!(
            state.error.is_some(),
            "the last failure should still explain why"
        );

        cleanup(&dir);
    }

    #[test]
    fn next_moves_to_the_following_track() {
        let dir = fixture_dir("next");
        let path_a = dir.join("a.wav");
        let path_b = dir.join("b.wav");
        write_fixture(&path_a, 3.0, 440.0);
        write_fixture(&path_b, 3.0, 660.0);

        let player = player_with(
            |_| Box::new(PacedSink::default()) as Box<dyn AudioSink>,
            FixtureResolver::default()
                .with_fixture("t1", &path_a)
                .with_fixture("t2", &path_b),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 3), track("t2", 3)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        wait_until(&player, Duration::from_secs(3), |s| {
            s.status == PlaybackStatus::Playing
        });

        pollster::block_on(player.next()).unwrap();
        let state = wait_until(&player, Duration::from_secs(3), |s| {
            s.queue_index == Some(1)
        });
        assert_eq!(state.queue_index, Some(1));

        cleanup(&dir);
    }

    #[test]
    fn previous_just_after_starting_restarts_rather_than_moving_back() {
        let dir = fixture_dir("previous-restart-only-track");
        let path = dir.join("a.wav");
        write_fixture(&path, 3.0, 440.0);

        let player = player_with(
            |_| Box::new(PacedSink::default()) as Box<dyn AudioSink>,
            FixtureResolver::default().with_fixture("t1", &path),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 3)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        wait_until(&player, Duration::from_secs(3), |s| {
            s.status == PlaybackStatus::Playing
        });

        pollster::block_on(player.previous()).unwrap();
        let state = player.state();
        assert_eq!(
            state.queue_index,
            Some(0),
            "there is no earlier track; previous() should restart this one"
        );

        cleanup(&dir);
    }

    #[test]
    fn previous_past_three_seconds_restarts_the_current_track() {
        let dir = fixture_dir("previous-restart");
        let path = dir.join("a.wav");
        write_fixture(&path, 6.0, 440.0);

        let sink = PacedSink::default();
        let player = player_with(
            move |_| Box::new(sink.clone()) as Box<dyn AudioSink>,
            FixtureResolver::default().with_fixture("t1", &path),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 6)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        let past_three = wait_until(&player, Duration::from_secs(6), |s| {
            s.position.as_secs() > 3
        });
        assert!(
            past_three.position.as_secs() > 3,
            "test setup should reach 3s"
        );

        pollster::block_on(player.previous()).unwrap();
        let state = wait_until(&player, Duration::from_secs(3), |s| {
            s.position.as_secs() < 2
        });
        assert_eq!(
            state.queue_index,
            Some(0),
            "restarting must not move the queue index"
        );
        assert!(
            state.position.as_secs() < 2,
            "previous() past 3s should have restarted the track, not kept its position"
        );

        cleanup(&dir);
    }

    #[test]
    fn gapless_prefetch_continues_without_reopening_the_sink() {
        let dir = fixture_dir("gapless");
        let path_a = dir.join("a.wav");
        let path_b = dir.join("b.wav");
        write_fixture(&path_a, 1.0, 440.0);
        write_fixture(&path_b, 1.0, 660.0);

        let sink = PacedSink::default();
        let opens = sink.opens.clone();
        let player = player_with(
            move |_| Box::new(sink.clone()) as Box<dyn AudioSink>,
            FixtureResolver::default()
                .with_fixture("t1", &path_a)
                .with_fixture("t2", &path_b),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 1), track("t2", 1)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        let state = wait_until(&player, Duration::from_secs(5), |s| {
            s.queue_index == Some(1)
        });
        assert_eq!(
            state.queue_index,
            Some(1),
            "should have advanced to the second track automatically"
        );
        assert_eq!(
            opens.load(Ordering::SeqCst),
            1,
            "same rate/channels: the sink should never have been reopened"
        );

        cleanup(&dir);
    }

    #[test]
    fn a_track_that_fails_to_resolve_is_skipped_automatically() {
        let dir = fixture_dir("failed-skip");
        let path_a = dir.join("a.wav");
        let path_c = dir.join("c.wav");
        write_fixture(&path_a, 1.0, 440.0);
        write_fixture(&path_c, 1.0, 880.0);

        let sink = PacedSink::default();
        let player = player_with(
            move |_| Box::new(sink.clone()) as Box<dyn AudioSink>,
            // "t2" is deliberately left unregistered, standing in for a track that
            // fails to resolve (geo-blocked/unavailable/subscription).
            FixtureResolver::default()
                .with_fixture("t1", &path_a)
                .with_fixture("t3", &path_c),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 1), track("t2", 1), track("t3", 1)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        let state = wait_until(&player, Duration::from_secs(5), |s| {
            s.queue_index == Some(2)
        });
        assert_eq!(
            state.queue_index,
            Some(2),
            "the unresolvable middle track should have been skipped automatically"
        );
        assert_eq!(state.status, PlaybackStatus::Playing);

        cleanup(&dir);
    }

    #[test]
    fn enqueue_next_after_a_prefetch_redoes_it_for_the_new_next_track() {
        let dir = fixture_dir("enqueue-next-reprefetch");
        let path_a = dir.join("a.wav");
        let path_b = dir.join("b.wav");
        let path_c = dir.join("c.wav");
        write_fixture(&path_a, 6.0, 440.0);
        write_fixture(&path_b, 1.0, 660.0);
        write_fixture(&path_c, 1.0, 880.0);

        let sink = PacedSink::default();
        let resolver = FixtureResolver::default()
            .with_fixture("t1", &path_a)
            .with_fixture("t2", &path_b)
            .with_fixture("t3", &path_c);
        let log = resolver.resolved_log();
        let player = player_with(
            move |_| Box::new(sink.clone()) as Box<dyn AudioSink>,
            resolver,
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 6), track("t2", 1)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        // A 6s track is inside the 10s-remaining prefetch window from its first
        // position tick, so "t2" is pre-opened almost immediately.
        assert!(
            wait_for_resolve(&log, "t2", Duration::from_secs(4)),
            "test setup: the gapless prefetch of t2 should have happened, saw {:?}",
            logged(&log)
        );

        pollster::block_on(player.enqueue_next(vec![track("t3", 1)])).unwrap();
        assert!(
            wait_for_resolve(&log, "t3", Duration::from_secs(4)),
            "enqueue-next must cancel the stale prefetch and redo it for t3, saw {:?}",
            logged(&log)
        );
        let state = player.state();
        assert_eq!(
            state
                .queue
                .iter()
                .map(|t| t.id.as_str())
                .collect::<Vec<_>>(),
            ["t1", "t2"],
            "enqueue_next goes to the user queue, not the context"
        );
        assert_eq!(state.queue_index, Some(0));
        assert_eq!(
            state
                .user_queue
                .iter()
                .map(|t| t.id.as_str())
                .collect::<Vec<_>>(),
            ["t3"]
        );

        cleanup(&dir);
    }

    /// The same cancel-and-redo as the WAV test above, but with DASH sources, where a
    /// stale prefetch is not just a wasted resolve: a pre-opened `DashSource` has a
    /// fetch thread pulling segments. Each track gets its own fixture server, so which
    /// track the engine is actually fetching is directly observable.
    #[test]
    fn enqueue_next_during_a_dash_prefetch_redoes_it_for_the_new_track() {
        let playing = crate::dash_fixture::DashFixtureServer::start();
        let stale = crate::dash_fixture::DashFixtureServer::start();
        let fresh = crate::dash_fixture::DashFixtureServer::start();

        let sink = PacedSink::default();
        let resolver = FixtureResolver::default()
            .with_dash("t1", playing.stream())
            .with_dash("t2", stale.stream())
            .with_dash("t3", fresh.stream());
        let log = resolver.resolved_log();
        let player = player_with(
            move |_| Box::new(sink.clone()) as Box<dyn AudioSink>,
            resolver,
        );
        // Autoplay off: under load the 2 s tracks can finish before `enqueue_next` below
        // lands, and an autoplay fetch for the then-final track would append a
        // recommended track to the very queue this test is observing.
        player.set_autoplay(false);

        pollster::block_on(player.load_queue(
            vec![track("t1", 2), track("t2", 2)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        // A 2s track is inside the 10s-remaining prefetch window from its first
        // position tick, so "t2" is pre-opened — and its fetch thread started —
        // almost immediately.
        assert!(
            wait_for_resolve(&log, "t2", Duration::from_secs(10)),
            "test setup: the gapless prefetch of t2 should have happened, saw {:?}",
            logged(&log)
        );
        let stale_before = wait_for_requests(&stale, Duration::from_secs(10));
        assert!(
            stale_before > 0,
            "test setup: the stale prefetch should have started fetching segments"
        );

        pollster::block_on(player.enqueue_next(vec![track("t3", 2)])).unwrap();
        assert!(
            wait_for_resolve(&log, "t3", Duration::from_secs(10)),
            "enqueue-next must redo the prefetch for t3, saw {:?}",
            logged(&log)
        );
        assert!(
            wait_for_requests(&fresh, Duration::from_secs(10)) > 0,
            "the redone prefetch should be fetching the newly enqueued track's segments"
        );

        let state = player.state();
        assert_eq!(
            state
                .queue
                .iter()
                .map(|t| t.id.as_str())
                .collect::<Vec<_>>(),
            ["t1", "t2"],
            "enqueue_next goes to the user queue, not the context"
        );
        assert_eq!(state.queue_index, Some(0));
        assert_eq!(
            state
                .user_queue
                .iter()
                .map(|t| t.id.as_str())
                .collect::<Vec<_>>(),
            ["t3"]
        );

        // The engine keeps exactly one pre-opened track, so applying the `QueueNext`
        // for t3 drops the t2 source, and both `DashSource::drop` and (under the
        // default `BufferAhead::Long`) `SpoolSource::drop` join their threads
        // (`audio-engine`'s `source::dash` and `source::spool` tests cover those joins,
        // and that no segment is requested after them, directly). What is observable
        // from here is that dropping it really does stop the fetching for good, not a
        // bound on how many requests happened before the drop: `BufferAhead::Long`
        // spools a prefetched next track in full as fast as the network gives it,
        // deliberately well past the old in-memory prefetch window, so "t2" may already
        // have made many requests — some still in flight — by the time `enqueue_next`
        // is observed to have switched over to "t3".
        let settled = wait_for_requests_to_settle(&stale, Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(
            stale.request_count(),
            settled,
            "the cancelled prefetch should have made no more requests once it settled"
        );
    }

    #[test]
    fn jump_to_starts_the_requested_queue_entry() {
        let dir = fixture_dir("jump-to");
        let path_a = dir.join("a.wav");
        let path_c = dir.join("c.wav");
        write_fixture(&path_a, 6.0, 440.0);
        write_fixture(&path_c, 6.0, 880.0);

        let sink = PacedSink::default();
        let player = player_with(
            move |_| Box::new(sink.clone()) as Box<dyn AudioSink>,
            FixtureResolver::default()
                .with_fixture("t1", &path_a)
                .with_fixture("t3", &path_c),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 6), track("t2", 6), track("t3", 6)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        wait_until(&player, Duration::from_secs(3), |s| {
            s.status == PlaybackStatus::Playing
        });

        pollster::block_on(player.jump_to(2)).unwrap();
        let state = wait_until(&player, Duration::from_secs(3), |s| {
            s.queue_index == Some(2)
        });
        assert_eq!(state.queue_index, Some(2));
        assert_eq!(state.status, PlaybackStatus::Playing);

        cleanup(&dir);
    }

    #[test]
    fn removing_the_playing_track_moves_onto_the_one_after_it() {
        let dir = fixture_dir("remove-current");
        let path_a = dir.join("a.wav");
        let path_b = dir.join("b.wav");
        write_fixture(&path_a, 6.0, 440.0);
        write_fixture(&path_b, 6.0, 660.0);

        let sink = PacedSink::default();
        let player = player_with(
            move |_| Box::new(sink.clone()) as Box<dyn AudioSink>,
            FixtureResolver::default()
                .with_fixture("t1", &path_a)
                .with_fixture("t2", &path_b),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 6), track("t2", 6)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        wait_until(&player, Duration::from_secs(3), |s| {
            s.status == PlaybackStatus::Playing
        });

        pollster::block_on(player.remove_from_queue(0)).unwrap();
        let state = wait_until(&player, Duration::from_secs(3), |s| s.queue.len() == 1);
        assert_eq!(
            state
                .queue
                .iter()
                .map(|t| t.id.as_str())
                .collect::<Vec<_>>(),
            ["t2"]
        );
        assert_eq!(state.queue_index, Some(0));

        cleanup(&dir);
    }

    #[test]
    fn removing_the_only_track_stops_and_empties_the_state() {
        let dir = fixture_dir("remove-only");
        let path = dir.join("a.wav");
        write_fixture(&path, 6.0, 440.0);

        let sink = PacedSink::default();
        let player = player_with(
            move |_| Box::new(sink.clone()) as Box<dyn AudioSink>,
            FixtureResolver::default().with_fixture("t1", &path),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 6)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        wait_until(&player, Duration::from_secs(3), |s| {
            s.status == PlaybackStatus::Playing
        });

        pollster::block_on(player.remove_from_queue(0)).unwrap();
        let state = player.state();
        assert!(state.queue.is_empty());
        assert_eq!(state.queue_index, None);

        cleanup(&dir);
    }

    #[test]
    fn shuffle_and_repeat_are_visible_in_the_player_state_and_survive_a_new_queue() {
        let dir = fixture_dir("shuffle-repeat-state");
        let path = dir.join("a.wav");
        write_fixture(&path, 6.0, 440.0);

        let sink = PacedSink::default();
        let player = player_with(
            move |_| Box::new(sink.clone()) as Box<dyn AudioSink>,
            FixtureResolver::default().with_fixture("t1", &path),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 6), track("t2", 6), track("t3", 6)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        pollster::block_on(player.set_shuffle(ShuffleMode::Tracks)).unwrap();
        pollster::block_on(player.set_repeat(RepeatMode::All)).unwrap();

        let state = player.state();
        assert_eq!(state.shuffle, ShuffleMode::Tracks);
        assert_eq!(state.repeat, RepeatMode::All);
        assert_eq!(
            state.current_track().map(|t| t.id.as_str().to_string()),
            Some("t1".to_string()),
            "shuffling must leave the playing track in place"
        );

        // A reshuffle re-orders what is still to come and nothing else: the track
        // playing keeps playing (the queue's own tests cover the order itself).
        pollster::block_on(player.reshuffle()).unwrap();
        let state = player.state();
        assert_eq!(state.shuffle, ShuffleMode::Tracks);
        assert_eq!(
            state.current_track().map(|t| t.id.as_str().to_string()),
            Some("t1".to_string()),
            "a reshuffle must not restart the queue on another track"
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 6)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        let state = player.state();
        assert!(
            state.shuffle.is_on(),
            "shuffle must survive loading a new queue"
        );
        assert_eq!(state.repeat, RepeatMode::All);

        pollster::block_on(player.set_shuffle(ShuffleMode::Off)).unwrap();
        assert_eq!(player.state().shuffle, ShuffleMode::Off);

        cleanup(&dir);
    }

    #[test]
    fn clear_queue_after_current_leaves_only_the_playing_track() {
        let dir = fixture_dir("clear-after-current");
        let path = dir.join("a.wav");
        write_fixture(&path, 6.0, 440.0);

        let sink = PacedSink::default();
        let player = player_with(
            move |_| Box::new(sink.clone()) as Box<dyn AudioSink>,
            FixtureResolver::default().with_fixture("t1", &path),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 6), track("t2", 6), track("t3", 6)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        pollster::block_on(player.clear_queue_after_current()).unwrap();

        let state = player.state();
        assert_eq!(state.queue.len(), 1);
        assert_eq!(state.queue_index, Some(0));

        cleanup(&dir);
    }

    #[test]
    fn moving_a_queue_entry_keeps_playback_on_the_same_track() {
        let dir = fixture_dir("move-in-queue");
        let path = dir.join("a.wav");
        write_fixture(&path, 6.0, 440.0);

        let sink = PacedSink::default();
        let player = player_with(
            move |_| Box::new(sink.clone()) as Box<dyn AudioSink>,
            FixtureResolver::default().with_fixture("t1", &path),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 6), track("t2", 6), track("t3", 6)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        pollster::block_on(player.move_in_queue(0, 2)).unwrap();

        let state = player.state();
        assert_eq!(
            state
                .queue
                .iter()
                .map(|t| t.id.as_str())
                .collect::<Vec<_>>(),
            ["t2", "t3", "t1"]
        );
        assert_eq!(state.queue_index, Some(2));

        cleanup(&dir);
    }

    #[test]
    fn jumping_into_the_user_queue_plays_that_entry_and_keeps_the_context_resume_point() {
        let dir = fixture_dir("jump-user-queue");
        let path = dir.join("a.wav");
        let path_u1 = dir.join("u1.wav");
        let path_u2 = dir.join("u2.wav");
        write_fixture(&path, 6.0, 440.0);
        write_fixture(&path_u1, 6.0, 550.0);
        write_fixture(&path_u2, 6.0, 660.0);

        let sink = PacedSink::default();
        let player = player_with(
            move |_| Box::new(sink.clone()) as Box<dyn AudioSink>,
            FixtureResolver::default()
                .with_fixture("t1", &path)
                .with_fixture("u1", &path_u1)
                .with_fixture("u2", &path_u2),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 6), track("t2", 6)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        wait_until(&player, Duration::from_secs(3), |s| {
            s.status == PlaybackStatus::Playing
        });

        pollster::block_on(player.enqueue_last(vec![track("u1", 6), track("u2", 6)])).unwrap();
        pollster::block_on(player.jump_to_user_queue(1)).unwrap();

        let state = player.state();
        assert_eq!(
            state.current_track().map(|t| t.id.as_str()),
            Some("u2"),
            "jumping to position 1 should play u2, discarding u1"
        );
        assert!(
            state.user_queue.is_empty(),
            "u1 was skipped over and u2 was taken out to play"
        );
        assert_eq!(
            state
                .queue
                .iter()
                .map(|t| t.id.as_str())
                .collect::<Vec<_>>(),
            ["t1", "t2"],
            "the context is untouched by a user-queue jump"
        );
        assert_eq!(
            state.queue_index,
            Some(0),
            "still the context's resume point"
        );

        cleanup(&dir);
    }

    #[test]
    fn a_hi_res_dash_track_plays_through_the_player() {
        let server = crate::dash_fixture::DashFixtureServer::start();
        let player = player_with(
            |_| Box::new(PacedSink::default()) as Box<dyn AudioSink>,
            FixtureResolver::default().with_dash("t1", server.stream()),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 2)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        let state = wait_until(&player, Duration::from_secs(10), |s| {
            s.status == PlaybackStatus::Playing && s.position.as_secs() >= 1
        });
        assert_eq!(state.status, PlaybackStatus::Playing);
        assert!(
            state.position.as_secs() >= 1,
            "a dash stream should have played at least a second, got {:?}",
            state.position
        );
        assert_eq!(
            state.stream.as_ref().and_then(|s| s.sample_rate),
            Some(44_100),
            "the badge should show the rate the init segment actually decodes at"
        );
    }

    #[test]
    fn two_dash_tracks_advance_gaplessly_without_reopening_the_sink() {
        let server = crate::dash_fixture::DashFixtureServer::start();
        let sink = PacedSink::default();
        let opens = sink.opens.clone();
        let player = player_with(
            move |_| Box::new(sink.clone()) as Box<dyn AudioSink>,
            FixtureResolver::default()
                .with_dash("t1", server.stream())
                .with_dash("t2", server.stream()),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 2), track("t2", 2)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        let state = wait_until(&player, Duration::from_secs(15), |s| {
            s.queue_index == Some(1)
        });
        assert_eq!(
            state.queue_index,
            Some(1),
            "the prefetched dash track should have continued the stream"
        );
        assert_eq!(
            opens.load(Ordering::SeqCst),
            1,
            "same rate/channels: the sink should never have been reopened"
        );
    }

    #[test]
    fn seeking_a_dash_track_through_the_player_moves_the_position() {
        let server = crate::dash_fixture::DashFixtureServer::start();
        let player = player_with(
            |_| Box::new(PacedSink::default()) as Box<dyn AudioSink>,
            FixtureResolver::default().with_dash("t1", server.stream()),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 2)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        wait_until(&player, Duration::from_secs(10), |s| {
            s.status == PlaybackStatus::Playing
        });

        pollster::block_on(player.seek(TrackDuration::from(Duration::from_millis(1_500)))).unwrap();
        let state = wait_until(&player, Duration::from_secs(10), |s| {
            s.position.as_std().as_millis() >= 1_400
        });
        assert!(
            state.position.as_std().as_millis() >= 1_400,
            "the engine's time seek should have moved the position to ~1.5s, got {:?}",
            state.position
        );
        assert!(state.error.is_none(), "seek reported {:?}", state.error);
    }

    #[test]
    fn native_output_rate_reopens_the_sink_at_every_tracks_own_rate() {
        let dir = fixture_dir("rate-native");
        let sink = PacedSink::default();
        let rates = sink.opened_rates.clone();
        let player = player_with_policy(
            move |_| Box::new(sink.clone()) as Box<dyn AudioSink>,
            rate_change_queue(&dir),
            OutputRatePolicy::Native,
        );
        let states = player.subscribe();

        pollster::block_on(player.load_queue(
            vec![track("t1", 1), track("t2", 1), track("t3", 1)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        let state = wait_until(&player, Duration::from_secs(20), |s| {
            s.queue_index == Some(2) && s.position.as_std().as_millis() > 100
        });
        assert_eq!(state.queue_index, Some(2), "all three tracks should play");

        assert_eq!(
            rates.lock().unwrap().clone(),
            vec![44_100, 96_000, 48_000],
            "Native reopens the sink at each track's own rate"
        );
        assert_eq!(
            reported_rates(&states),
            vec![44_100, 96_000, 48_000],
            "FormatChanged should report each track's real rate"
        );

        cleanup(&dir);
    }

    #[test]
    fn a_fixed_output_rate_never_reopens_the_sink_across_a_rate_change() {
        let dir = fixture_dir("rate-fixed");
        let sink = PacedSink::default();
        let rates = sink.opened_rates.clone();
        let player = player_with_policy(
            move |_| Box::new(sink.clone()) as Box<dyn AudioSink>,
            rate_change_queue(&dir),
            OutputRatePolicy::Fixed(48_000),
        );
        let states = player.subscribe();

        pollster::block_on(player.load_queue(
            vec![track("t1", 1), track("t2", 1), track("t3", 1)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        let state = wait_until(&player, Duration::from_secs(20), |s| {
            s.queue_index == Some(2) && s.position.as_std().as_millis() > 100
        });
        assert_eq!(state.queue_index, Some(2), "all three tracks should play");

        assert_eq!(
            rates.lock().unwrap().clone(),
            vec![48_000],
            "Fixed opens the device once and resamples every track into it"
        );
        assert_eq!(
            reported_rates(&states),
            vec![44_100, 96_000, 48_000],
            "the badge still follows the track, not the device"
        );

        cleanup(&dir);
    }

    #[test]
    fn dropping_the_player_joins_its_threads_promptly() {
        let dir = fixture_dir("shutdown");
        let path = dir.join("a.wav");
        write_fixture(&path, 2.0, 440.0);

        let player = player_with(
            |_| Box::new(PacedSink::default()) as Box<dyn AudioSink>,
            FixtureResolver::default().with_fixture("t1", &path),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 2)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        wait_until(&player, Duration::from_secs(3), |s| {
            s.status == PlaybackStatus::Playing
        });

        let started = Instant::now();
        drop(player);
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "dropping the player took too long: {:?}",
            started.elapsed()
        );

        cleanup(&dir);
    }

    /// The whole autoplay path (phase 25/D18), through a real queue and engine: a
    /// one-track queue with repeat off starts its only track, which is already the
    /// end, so the event thread fetches a station and appends it as ordinary queue
    /// entries marked `QueueOrigin::Autoplay` — without ever disturbing the original
    /// `Context` entry.
    #[test]
    fn autoplay_appends_a_recommended_station_when_the_queue_ends() {
        let dir = fixture_dir("autoplay-success");
        let path = dir.join("a.wav");
        write_fixture(&path, 2.0, 440.0);

        let player = player_with_radio(
            |_| Box::new(PacedSink::default()) as Box<dyn AudioSink>,
            FixtureResolver::default().with_fixture("t1", &path),
            Arc::new(app_fakes::FakeRadio::new()),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 2)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();

        let state = wait_until(&player, Duration::from_secs(3), |s| s.queue.len() > 1);
        assert!(
            state.queue.len() > 1,
            "the fake radio's candidates should have been appended"
        );
        assert_eq!(state.queue_origins.len(), state.queue.len());
        assert_eq!(state.queue_origins[0], app_core::QueueOrigin::Context);
        assert!(
            state.queue_origins[1..]
                .iter()
                .all(|origin| *origin == app_core::QueueOrigin::Autoplay),
            "{:?}",
            state.queue_origins
        );
        assert!(
            !state.queue[1..]
                .iter()
                .any(|track| track.id.as_str() == "t1"),
            "the track already in the queue must never be queued again"
        );

        cleanup(&dir);
    }

    /// A radio source whose first `candidates` call blocks until the test releases it
    /// (via the `Sender` returned alongside it) — deterministic, unlike `app_fakes`'s
    /// `Sim::delay`, so a test can land another call in the exact window while the fetch
    /// is in flight. Every call after the first returns no candidates immediately,
    /// standing in for "nothing new to add", so a second, legitimately-triggered fetch
    /// (the newly loaded queue is also one track with repeat off) cannot itself pollute
    /// the assertion.
    struct GatedRadio {
        gate: std::sync::Mutex<Option<std::sync::mpsc::Receiver<()>>>,
        tracks: Vec<Track>,
        calls: AtomicU32,
    }

    impl GatedRadio {
        fn new(tracks: Vec<Track>) -> (Self, std::sync::mpsc::Sender<()>) {
            let (tx, rx) = std::sync::mpsc::channel();
            (
                Self {
                    gate: std::sync::Mutex::new(Some(rx)),
                    tracks,
                    calls: AtomicU32::new(0),
                },
                tx,
            )
        }
    }

    impl app_core::RadioSource for GatedRadio {
        fn candidates(&self, seeds: Vec<TrackId>) -> BoxFuture<'_, Result<Vec<Track>, CoreError>> {
            if seeds.is_empty() {
                return Box::pin(async { Ok(Vec::new()) });
            }
            let first_call = self.calls.fetch_add(1, Ordering::SeqCst) == 0;
            let tracks = if first_call {
                self.tracks.clone()
            } else {
                Vec::new()
            };
            let receiver = if first_call {
                self.gate.lock().unwrap_or_else(|e| e.into_inner()).take()
            } else {
                None
            };
            Box::pin(async move {
                if let Some(receiver) = receiver {
                    let _ = receiver.recv();
                }
                Ok(tracks)
            })
        }
    }

    /// F-3: an autoplay fetch started for a queue that gets replaced before the fetch
    /// resolves must never land on the queue that replaced it. Without the generation
    /// guard, album A's "recommended" station — fetched right as its only track starts,
    /// then held by the gate — appends onto album B's queue the moment it is released,
    /// even though the user moved on to B well before the network round trip finished.
    #[test]
    fn a_stale_autoplay_fetch_never_appends_to_a_newly_loaded_queue() {
        let dir = fixture_dir("autoplay-stale-generation");
        let path_a = dir.join("a.wav");
        let path_b = dir.join("b.wav");
        write_fixture(&path_a, 2.0, 440.0);
        write_fixture(&path_b, 2.0, 660.0);

        let (radio, release) = GatedRadio::new(vec![track("recommended", 3)]);
        let player = player_with_radio(
            |_| Box::new(PacedSink::default()) as Box<dyn AudioSink>,
            FixtureResolver::default()
                .with_fixture("t1", &path_a)
                .with_fixture("t2", &path_b),
            Arc::new(radio),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 2)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        wait_until(&player, Duration::from_secs(3), |s| {
            s.status == PlaybackStatus::Playing
        });
        // Gives album A's autoplay fetch time to start and land on the gate before the
        // queue underneath it is replaced.
        std::thread::sleep(Duration::from_millis(300));

        pollster::block_on(player.load_queue(
            vec![track("t2", 2)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        wait_until(&player, Duration::from_secs(3), |s| {
            s.status == PlaybackStatus::Playing
        });

        release
            .send(())
            .expect("the fetch thread is still waiting on the gate");
        // No success signal to wait for on purpose: the assertion is that the stale
        // fetch's result never lands, so the window is a fixed one.
        std::thread::sleep(Duration::from_millis(300));

        let state = player.state();
        assert_eq!(
            state.queue.len(),
            1,
            "the stale fetch from album A must not append to album B's queue: {:?}",
            state.queue
        );
        assert_eq!(state.queue[0].id.as_str(), "t2");

        cleanup(&dir);
    }

    /// A radio source that fails leaves the queue exactly as it was — the queue ends
    /// exactly as it did before autoplay existed, with nothing half-applied.
    #[test]
    fn a_failed_autoplay_fetch_leaves_the_queue_untouched() {
        let dir = fixture_dir("autoplay-failure");
        let path = dir.join("a.wav");
        write_fixture(&path, 2.0, 440.0);

        let player = player_with_radio(
            |_| Box::new(PacedSink::default()) as Box<dyn AudioSink>,
            FixtureResolver::default().with_fixture("t1", &path),
            Arc::new(app_fakes::FakeRadio::with_sim(app_fakes::Sim {
                delay: None,
                fail: true,
            })),
        );

        pollster::block_on(player.load_queue(
            vec![track("t1", 2)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        wait_until(&player, Duration::from_secs(3), |s| {
            s.status == PlaybackStatus::Playing
        });
        // There is no success signal to wait for here on purpose: the assertion is
        // that nothing ever arrives, so the wait has to be a fixed one.
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(player.state().queue.len(), 1, "a failed fetch adds nothing");

        cleanup(&dir);
    }

    /// `set_autoplay(false)` must stop a queue end from fetching at all, same as never
    /// having the feature.
    #[test]
    fn autoplay_off_never_fetches() {
        let dir = fixture_dir("autoplay-off");
        let path = dir.join("a.wav");
        write_fixture(&path, 2.0, 440.0);

        let player = player_with_radio(
            |_| Box::new(PacedSink::default()) as Box<dyn AudioSink>,
            FixtureResolver::default().with_fixture("t1", &path),
            Arc::new(app_fakes::FakeRadio::new()),
        );
        player.set_autoplay(false);

        pollster::block_on(player.load_queue(
            vec![track("t1", 2)],
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();
        wait_until(&player, Duration::from_secs(3), |s| {
            s.status == PlaybackStatus::Playing
        });
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(
            player.state().queue.len(),
            1,
            "autoplay is off: nothing should have been fetched"
        );

        cleanup(&dir);
    }
}
