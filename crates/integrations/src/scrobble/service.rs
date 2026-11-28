use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

use app_core::{Player, PlayerState};

use crate::backoff::Backoff;
use crate::scrobble::ScrobbleConfig;
use crate::scrobble::queue::{ListenQueue, QueueError};
use crate::scrobble::scrobbler::Scrobbler;
use crate::scrobble::stats::ScrobbleStats;
use crate::scrobble::tracker::{ListenTracker, TrackerEvent};

/// How long the worker waits for a player update before retrying the queue.
const POLL: Duration = Duration::from_millis(250);

/// What one `flush` did, for logs and tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlushOutcome {
    /// Nothing to send.
    Idle,
    /// Backing off; the retry is not due yet.
    Waiting,
    /// This many listens were accepted.
    Sent(usize),
    /// This many listens were dropped, because the service refused them for good.
    Dropped(usize),
    /// Failed; the next attempt is after this delay.
    Retrying(Duration),
    /// The credential needs the user. Nothing will be sent until they fix it; the queue is
    /// kept, so nothing is lost.
    NeedsAttention,
}

/// Tracker plus queue plus one service: the whole scrobbling pipeline, minus the thread.
///
/// Separate from the thread on purpose: `observe` and `flush` are driven by tests directly
/// (with an injected clock), so the retry and drop behaviour is covered without sleeping.
pub struct ScrobbleService {
    scrobbler: Arc<dyn Scrobbler>,
    tracker: ListenTracker,
    queue: ListenQueue,
    config: ScrobbleConfig,
    backoff: Backoff,
    retry_at: Option<Instant>,
}

impl ScrobbleService {
    pub fn new(scrobbler: Arc<dyn Scrobbler>, queue: ListenQueue, config: ScrobbleConfig) -> Self {
        let backoff = Backoff::new(
            Duration::from_secs(config.retry_base_secs.max(1)),
            Duration::from_secs(config.retry_max_secs.max(1)),
        );
        Self {
            scrobbler,
            tracker: ListenTracker::default(),
            queue,
            config,
            backoff,
            retry_at: None,
        }
    }

    pub fn queue_len(&self) -> usize {
        self.queue.len()
    }

    /// Feeds a player snapshot through the tracker: now-playing goes straight out (it is
    /// worthless later), a due listen goes on the queue.
    pub fn observe(&mut self, state: &PlayerState, now: SystemTime) {
        for event in self.tracker.observe(state, now) {
            match event {
                TrackerEvent::NowPlaying(info) => {
                    if let Err(err) = self.scrobbler.now_playing(&info) {
                        tracing::debug!(
                            service = self.scrobbler.name(),
                            %err,
                            "could not send now-playing"
                        );
                    }
                }
                TrackerEvent::Scrobble(listen) => {
                    tracing::info!(
                        service = self.scrobbler.name(),
                        title = %listen.info.title,
                        "queueing a listen"
                    );
                    if let Err(err) = self.queue.push(listen) {
                        tracing::warn!(%err, "could not write the scrobble queue");
                    }
                }
            }
        }
    }

    /// Tries to send the oldest batch, if a retry is due.
    pub fn flush(&mut self, now: Instant) -> FlushOutcome {
        if self.queue.is_empty() {
            return FlushOutcome::Idle;
        }
        if self.retry_at.is_some_and(|at| now < at) {
            return FlushOutcome::Waiting;
        }
        let batch = self.queue.front_batch(self.scrobbler.batch_size().max(1));
        let count = batch.len();
        match self.scrobbler.submit(&batch) {
            Ok(()) => {
                report(self.queue.accepted(count));
                self.backoff.reset();
                self.retry_at = None;
                tracing::info!(service = self.scrobbler.name(), count, "scrobbled");
                FlushOutcome::Sent(count)
            }
            Err(err) if err.is_permanent() => {
                report(self.queue.rejected(count, &err.to_string()));
                self.backoff.reset();
                self.retry_at = None;
                FlushOutcome::Dropped(count)
            }
            Err(err) if err.needs_attention() => {
                let delay = self.backoff.next_delay();
                self.retry_at = Some(now + delay);
                tracing::warn!(service = self.scrobbler.name(), %err, "scrobbling is paused");
                FlushOutcome::NeedsAttention
            }
            Err(err) => {
                let delay = err
                    .retry_after()
                    .unwrap_or_else(|| self.backoff.next_delay());
                self.retry_at = Some(now + delay);
                report(self.queue.failed(count, self.config.max_attempts));
                tracing::debug!(
                    service = self.scrobbler.name(),
                    %err,
                    retry_in = delay.as_secs(),
                    "scrobble submission failed"
                );
                FlushOutcome::Retrying(delay)
            }
        }
    }
}

fn report(result: Result<(), QueueError>) {
    if let Err(err) = result {
        tracing::warn!(%err, "could not write the scrobble queue");
    }
}

/// A running scrobble worker. Dropping it (or `shutdown`) stops the thread.
#[derive(Debug)]
pub struct ScrobbleHandle {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    service: &'static str,
    stats: Arc<ScrobbleStats>,
}

impl ScrobbleHandle {
    /// The live queue length and last-submitted time, for the settings page.
    pub fn stats(&self) -> &Arc<ScrobbleStats> {
        &self.stats
    }

    /// Stops the worker and waits for its thread. Idempotent.
    pub fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::warn!(service = self.service, "the scrobble thread panicked");
        }
    }
}

impl Drop for ScrobbleHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Starts a scrobble worker: it follows the player, queues listens and retries the queue
/// with backoff. Network work happens on this thread only.
pub fn start(
    player: Arc<dyn Player>,
    scrobbler: Arc<dyn Scrobbler>,
    queue: ListenQueue,
    config: ScrobbleConfig,
) -> Result<ScrobbleHandle, std::io::Error> {
    let name = scrobbler.name();
    let updates = player.subscribe();
    let mut service = ScrobbleService::new(scrobbler, queue, config);
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = Arc::clone(&stop);
    let stats = Arc::new(ScrobbleStats::new());
    stats.set_queued(service.queue_len());
    let thread_stats = Arc::clone(&stats);

    let thread = thread::Builder::new()
        .name(format!("dunlin-scrobble-{name}"))
        .spawn(move || {
            while !thread_stop.load(Ordering::Relaxed) {
                match updates.recv_timeout(POLL) {
                    Ok(state) => service.observe(&state, SystemTime::now()),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
                if let FlushOutcome::Sent(_) = service.flush(Instant::now()) {
                    thread_stats.record_submission(SystemTime::now());
                }
                thread_stats.set_queued(service.queue_len());
            }
            tracing::debug!(service = name, "the scrobble worker stopped");
        })?;

    Ok(ScrobbleHandle {
        stop,
        thread: Some(thread),
        service: name,
        stats,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scrobble::error::ScrobbleError;
    use crate::scrobble::testing::RecordingScrobbler;
    use crate::scrobble::tracker::TrackerRules;
    use app_core::{PlaybackStatus, TrackDuration};
    use app_fakes::FakePlayer;

    fn service(scrobbler: Arc<RecordingScrobbler>, dir: &tempfile::TempDir) -> ScrobbleService {
        let queue = ListenQueue::at(dir.path().join("scrobbles.jsonl"), 100).unwrap();
        ScrobbleService::new(scrobbler, queue, ScrobbleConfig::default())
    }

    /// A state that has already been played for `position` seconds, as the tracker would
    /// see it: it only counts steps it saw, so feed it second by second.
    fn play_to(service: &mut ScrobbleService, seconds: u64) {
        let mut tracks = app_fakes::build_tracks();
        tracks.truncate(1);
        tracks[0].duration = TrackDuration::from_secs(100);
        for second in 0..=seconds {
            let state = PlayerState {
                queue: tracks.clone(),
                queue_index: Some(0),
                status: PlaybackStatus::Playing,
                position: TrackDuration::from_secs(second),
                ..PlayerState::default()
            };
            service.observe(&state, SystemTime::UNIX_EPOCH + Duration::from_secs(second));
        }
    }

    #[test]
    fn a_track_start_sends_now_playing_immediately() {
        let dir = tempfile::tempdir().unwrap();
        let scrobbler = Arc::new(RecordingScrobbler::new());
        let mut service = service(scrobbler.clone(), &dir);
        play_to(&mut service, 1);
        assert_eq!(scrobbler.now_playing_count(), 1);
        assert_eq!(service.queue_len(), 0);
    }

    #[test]
    fn a_due_listen_is_queued_and_then_sent() {
        let dir = tempfile::tempdir().unwrap();
        let scrobbler = Arc::new(RecordingScrobbler::new());
        let mut service = service(scrobbler.clone(), &dir);
        play_to(&mut service, 50);
        assert_eq!(service.queue_len(), 1);

        assert_eq!(service.flush(Instant::now()), FlushOutcome::Sent(1));
        assert_eq!(scrobbler.submitted().len(), 1);
        assert_eq!(service.queue_len(), 0);
    }

    #[test]
    fn an_empty_queue_is_idle() {
        let dir = tempfile::tempdir().unwrap();
        let mut service = service(Arc::new(RecordingScrobbler::new()), &dir);
        assert_eq!(service.flush(Instant::now()), FlushOutcome::Idle);
    }

    #[test]
    fn a_transient_failure_keeps_the_listen_and_backs_off() {
        let dir = tempfile::tempdir().unwrap();
        let scrobbler = Arc::new(RecordingScrobbler::new());
        scrobbler.fail_next(ScrobbleError::Transient("offline".to_string()));
        let mut service = service(scrobbler.clone(), &dir);
        play_to(&mut service, 50);

        let now = Instant::now();
        let outcome = service.flush(now);
        assert!(matches!(outcome, FlushOutcome::Retrying(_)));
        assert_eq!(service.queue_len(), 1);

        // Not due yet, then due: the same listen goes out.
        assert_eq!(service.flush(now), FlushOutcome::Waiting);
        assert_eq!(
            service.flush(now + Duration::from_secs(3_600)),
            FlushOutcome::Sent(1)
        );
        assert_eq!(scrobbler.submitted().len(), 1);
    }

    #[test]
    fn a_rate_limit_waits_as_long_as_the_service_asked() {
        let dir = tempfile::tempdir().unwrap();
        let scrobbler = Arc::new(RecordingScrobbler::new());
        scrobbler.fail_next(ScrobbleError::RateLimited {
            retry_after: Some(Duration::from_secs(12)),
        });
        let mut service = service(scrobbler, &dir);
        play_to(&mut service, 50);

        let now = Instant::now();
        assert_eq!(
            service.flush(now),
            FlushOutcome::Retrying(Duration::from_secs(12))
        );
        assert_eq!(
            service.flush(now + Duration::from_secs(11)),
            FlushOutcome::Waiting
        );
        assert_eq!(
            service.flush(now + Duration::from_secs(13)),
            FlushOutcome::Sent(1)
        );
    }

    #[test]
    fn a_rejected_listen_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let scrobbler = Arc::new(RecordingScrobbler::new());
        scrobbler.fail_next(ScrobbleError::Rejected("malformed".to_string()));
        let mut service = service(scrobbler, &dir);
        play_to(&mut service, 50);

        assert_eq!(service.flush(Instant::now()), FlushOutcome::Dropped(1));
        assert_eq!(service.queue_len(), 0);
    }

    #[test]
    fn a_bad_credential_pauses_without_losing_the_listen() {
        let dir = tempfile::tempdir().unwrap();
        let scrobbler = Arc::new(RecordingScrobbler::new());
        scrobbler.fail_next(ScrobbleError::NeedsReauth);
        let mut service = service(scrobbler, &dir);
        play_to(&mut service, 50);

        assert_eq!(service.flush(Instant::now()), FlushOutcome::NeedsAttention);
        assert_eq!(service.queue_len(), 1);
    }

    #[test]
    fn a_now_playing_failure_is_not_queued() {
        let dir = tempfile::tempdir().unwrap();
        let scrobbler = Arc::new(RecordingScrobbler::new());
        scrobbler.fail_now_playing(ScrobbleError::Transient("offline".to_string()));
        let mut service = service(scrobbler, &dir);
        play_to(&mut service, 1);
        assert_eq!(service.queue_len(), 0);
    }

    #[test]
    fn listens_queued_while_offline_are_sent_in_order_when_the_service_returns() {
        let dir = tempfile::tempdir().unwrap();
        let scrobbler = Arc::new(RecordingScrobbler::new());
        let queue = ListenQueue::at(dir.path().join("scrobbles.jsonl"), 100).unwrap();
        let mut service = ScrobbleService::new(
            scrobbler.clone(),
            queue,
            ScrobbleConfig {
                retry_base_secs: 1,
                ..ScrobbleConfig::default()
            },
        );
        // Two listens, each from its own play-through of a short queue.
        let mut tracks = app_fakes::build_tracks();
        tracks.truncate(2);
        for track in &mut tracks {
            track.duration = TrackDuration::from_secs(60);
        }
        for (index, _) in tracks.iter().enumerate() {
            for second in 0..=30 {
                let state = PlayerState {
                    queue: tracks.clone(),
                    queue_index: Some(index),
                    status: PlaybackStatus::Playing,
                    position: TrackDuration::from_secs(second),
                    ..PlayerState::default()
                };
                service.observe(
                    &state,
                    SystemTime::UNIX_EPOCH + Duration::from_secs(index as u64 * 100 + second),
                );
            }
        }
        assert_eq!(service.queue_len(), 2);

        let now = Instant::now();
        assert_eq!(service.flush(now), FlushOutcome::Sent(1));
        assert_eq!(service.flush(now), FlushOutcome::Sent(1));
        let submitted = scrobbler.submitted();
        assert_eq!(submitted.len(), 2);
        assert!(submitted[0].started_at < submitted[1].started_at);
    }

    #[test]
    fn a_service_that_batches_sends_the_whole_queue_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let scrobbler = Arc::new(RecordingScrobbler::with_batch_size(50));
        let queue = ListenQueue::at(dir.path().join("scrobbles.jsonl"), 100).unwrap();
        let mut service = ScrobbleService::new(scrobbler.clone(), queue, ScrobbleConfig::default());
        let mut tracks = app_fakes::build_tracks();
        tracks.truncate(3);
        for track in &mut tracks {
            track.duration = TrackDuration::from_secs(60);
        }
        for index in 0..tracks.len() {
            for second in 0..=30 {
                let state = PlayerState {
                    queue: tracks.clone(),
                    queue_index: Some(index),
                    status: PlaybackStatus::Playing,
                    position: TrackDuration::from_secs(second),
                    ..PlayerState::default()
                };
                service.observe(
                    &state,
                    SystemTime::UNIX_EPOCH + Duration::from_secs(index as u64 * 100 + second),
                );
            }
        }
        assert_eq!(service.queue_len(), 3);
        assert_eq!(service.flush(Instant::now()), FlushOutcome::Sent(3));
        assert_eq!(scrobbler.submitted().len(), 3);
    }

    #[test]
    fn the_tracker_rules_are_the_documented_ones() {
        // Guards the two numbers both services agree on, independently of the tracker's
        // own tests.
        let rules = TrackerRules::default();
        assert_eq!(rules.min_track_secs, 30);
        assert_eq!(rules.max_required_secs, 240);
    }

    #[test]
    fn start_follows_the_player_and_shutdown_does_not_hang() {
        let dir = tempfile::tempdir().unwrap();
        let scrobbler = Arc::new(RecordingScrobbler::new());
        let queue = ListenQueue::at(dir.path().join("scrobbles.jsonl"), 100).unwrap();
        let player = Arc::new(FakePlayer::new());
        let mut handle = start(
            player.clone(),
            scrobbler.clone(),
            queue,
            ScrobbleConfig::default(),
        )
        .unwrap();

        pollster::block_on(player.load_queue(
            app_fakes::build_tracks(),
            0,
            app_core::PlayContext::None,
            String::new(),
        ))
        .unwrap();
        pollster::block_on(player.play()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while scrobbler.now_playing_count() == 0 {
            assert!(
                Instant::now() < deadline,
                "no now-playing reached the service"
            );
            thread::sleep(Duration::from_millis(10));
        }

        handle.shutdown();
        handle.shutdown();
    }
}
