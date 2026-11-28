use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

use app_core::{
    BackgroundRuntime, BoxFuture, CoreError, PlayContext, PlayReporter, Player, PlayerState,
    QualityPreference, StreamResolver, Track, TrackDuration,
};
use audio_engine::engine::{Command, Engine, OutputRatePolicy};
use audio_engine::sink::AudioSink;

use crate::events;
use crate::load::resolve_and_load;
use crate::queue::Queue;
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
    preference: QualityPreference,
    shutdown: Arc<AtomicBool>,
    events_thread: Option<JoinHandle<()>>,
}

impl EnginePlayer {
    pub fn new<F>(
        sink_factory: F,
        resolver: Arc<dyn StreamResolver>,
        reporter: Arc<dyn PlayReporter>,
        background: Arc<dyn BackgroundRuntime>,
        preference: QualityPreference,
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
            OutputRatePolicy::default(),
        )
    }

    /// As [`EnginePlayer::new`], but choosing how the output sink's rate follows each
    /// track's own rate. The default ([`OutputRatePolicy::Native`]) reopens the device at
    /// every track's native rate, so hi-res plays bit-exact; `Fixed` pins one device rate
    /// and resamples into it, so no rate change ever reopens the device. See the phase 2c
    /// report for the measurement behind that default.
    pub fn with_output_rate_policy<F>(
        sink_factory: F,
        resolver: Arc<dyn StreamResolver>,
        reporter: Arc<dyn PlayReporter>,
        background: Arc<dyn BackgroundRuntime>,
        preference: QualityPreference,
        policy: OutputRatePolicy,
    ) -> Self
    where
        F: Fn(Option<&str>) -> Box<dyn AudioSink> + Send + 'static,
    {
        let (engine, engine_events) = Engine::with_output_rate_policy(sink_factory, policy);
        // A freshly built `Engine` always has a live command sender; the fallback (a
        // sender whose lone receiver is immediately dropped, so every `send` fails
        // gracefully rather than panicking) only matters if that invariant ever changes.
        let command_sender = engine
            .command_sender()
            .unwrap_or_else(|| std::sync::mpsc::channel().0);
        let hub = Arc::new(StateHub::default());
        let shutdown = Arc::new(AtomicBool::new(false));
        let deps = events::Deps {
            resolver: resolver.clone(),
            reporter: reporter.clone(),
            background,
            preference,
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
            shutdown,
            events_thread: Some(events_thread),
        }
    }

    fn send(&self, command: Command) -> Result<(), CoreError> {
        self.command_sender
            .send(command)
            .map_err(|_| CoreError::Unavailable("the playback engine is not running".to_string()))
    }
}

impl Player for EnginePlayer {
    fn load_queue(
        &self,
        tracks: Vec<Track>,
        start_index: usize,
        context: PlayContext,
    ) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let track = self.hub.mutate(|inner| {
                let position = inner.state.position;
                crate::events::finish_current_listen(inner, position, self.reporter.as_ref());
                inner.queue = Queue::new(tracks, start_index);
                inner.context = context;
                inner.consecutive_failures = 0;
                inner.prefetch_attempted_for_index = None;
                inner.expecting_gapless_continue = false;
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
                        self.preference,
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
            self.send(Command::Play)
        })
    }

    fn pause(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.send(Command::Pause) })
    }

    fn next(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let track = self.hub.mutate(|inner| {
                let next = inner.queue.advance().cloned();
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
                        self.preference,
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
                        self.preference,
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

    fn state(&self) -> PlayerState {
        self.hub.snapshot()
    }

    fn subscribe(&self) -> Receiver<PlayerState> {
        self.hub.subscribe()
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
    use audio_engine::sink::WavSink;

    use super::*;

    fn fixture_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("playback-engine-player-{name}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn cleanup(dir: &std::path::Path) {
        let _ = std::fs::remove_dir_all(dir);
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
            id: TrackId::new(id),
            title: id.to_string(),
            artist_id: ArtistId::new("a1"),
            artist_name: "Artist".to_string(),
            album_id: AlbumId::new("al1"),
            album_title: "Album".to_string(),
            track_number: 1,
            duration: TrackDuration::from_secs(duration_secs),
            quality: Quality::Lossless,
            explicit: false,
            cover: None,
        }
    }

    /// Resolves to a fixture registered with `with_fixture` (a `file://` WAV) or
    /// `with_dash` (the committed DASH set over `dash_fixture`'s loopback server), or
    /// `CoreError` for anything else (standing in for a geo-blocked/unavailable track).
    #[derive(Default)]
    struct FixtureResolver {
        fixtures: HashMap<String, (StreamSource, Option<u32>)>,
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
    }

    impl StreamResolver for FixtureResolver {
        fn resolve(
            &self,
            track: TrackId,
            _preference: QualityPreference,
        ) -> BoxFuture<'_, Result<ResolvedStream, CoreError>> {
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
        EnginePlayer::new(
            sink_factory,
            Arc::new(resolver),
            Arc::new(app_fakes::NoopPlayReporter),
            Arc::new(app_fakes::ImmediateRuntime),
            QualityPreference::Max,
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
            policy,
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

    #[test]
    fn load_queue_then_play_starts_the_first_track() {
        let dir = fixture_dir("load-play");
        let path = dir.join("a.wav");
        write_fixture(&path, 2.0, 440.0);

        let player = player_with(
            |_| Box::new(PacedSink::default()) as Box<dyn AudioSink>,
            FixtureResolver::default().with_fixture("t1", &path),
        );

        pollster::block_on(player.load_queue(vec![track("t1", 2)], 0, PlayContext::None)).unwrap();
        let state = wait_until(&player, Duration::from_secs(3), |s| {
            s.status == PlaybackStatus::Playing
        });
        assert_eq!(state.status, PlaybackStatus::Playing);
        assert_eq!(state.queue_index, Some(0));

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

        pollster::block_on(player.load_queue(vec![track("t1", 3)], 0, PlayContext::None)).unwrap();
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

        pollster::block_on(player.load_queue(vec![track("t1", 6)], 0, PlayContext::None)).unwrap();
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
    fn a_hi_res_dash_track_plays_through_the_player() {
        let server = crate::dash_fixture::DashFixtureServer::start();
        let player = player_with(
            |_| Box::new(PacedSink::default()) as Box<dyn AudioSink>,
            FixtureResolver::default().with_dash("t1", server.stream()),
        );

        pollster::block_on(player.load_queue(vec![track("t1", 2)], 0, PlayContext::None)).unwrap();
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

        pollster::block_on(player.load_queue(vec![track("t1", 2)], 0, PlayContext::None)).unwrap();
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

        pollster::block_on(player.load_queue(vec![track("t1", 2)], 0, PlayContext::None)).unwrap();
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
}
