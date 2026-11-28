use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

use app_core::{Player, PlayerState};

use crate::backoff::Backoff;
use crate::presence::PresenceConfig;
use crate::presence::activity::{PresenceUpdate, activity};
use crate::presence::backend::PresenceBackend;
use crate::presence::error::PresenceError;

/// How long the worker waits for a player update before checking whether to stop.
const POLL: Duration = Duration::from_millis(250);
const RECONNECT_BASE: Duration = Duration::from_secs(15);
const RECONNECT_MAX: Duration = Duration::from_secs(300);

/// Keeps one backend in step with the player: connect when needed, send what changed,
/// clear when playback stops, and back off when Discord is not there.
///
/// The thread is in `start`; this type is driven directly by tests with an injected clock
/// and a fake backend.
pub struct PresenceService {
    backend: Box<dyn PresenceBackend>,
    config: PresenceConfig,
    connected: bool,
    backoff: Backoff,
    retry_at: Option<Instant>,
    last: Option<PresenceUpdate>,
}

impl PresenceService {
    pub fn new(backend: Box<dyn PresenceBackend>, config: PresenceConfig) -> Self {
        Self {
            backend,
            config,
            connected: false,
            backoff: Backoff::new(RECONNECT_BASE, RECONNECT_MAX),
            retry_at: None,
            last: None,
        }
    }

    /// Pushes one player snapshot to Discord, if anything changed.
    ///
    /// Returns the error for a test to inspect; the caller only logs it, because presence
    /// failing must never disturb playback.
    pub fn observe(
        &mut self,
        state: &PlayerState,
        now: SystemTime,
        monotonic: Instant,
    ) -> Result<(), PresenceError> {
        let update = activity(state, &self.config, now);
        // Discord animates the time bar itself, so an unchanged activity needs no update.
        if self.last.as_ref() == Some(&update) && self.connected {
            return Ok(());
        }
        if !self.connected {
            if self.retry_at.is_some_and(|at| monotonic < at) {
                return Ok(());
            }
            match self.backend.connect() {
                Ok(()) => {
                    self.connected = true;
                    self.backoff.reset();
                    self.retry_at = None;
                    // The remembered activity belongs to the old connection.
                    self.last = None;
                }
                Err(err) => {
                    let delay = self.backoff.next_delay();
                    self.retry_at = Some(monotonic + delay);
                    return Err(err);
                }
            }
        }
        let result = match &update {
            PresenceUpdate::Clear => self.backend.clear_activity(),
            PresenceUpdate::Set(activity) => self.backend.set_activity(activity),
        };
        match result {
            Ok(()) => {
                self.last = Some(update);
                Ok(())
            }
            Err(err) => {
                // A failed update means the socket is probably gone: reconnect next time.
                self.connected = false;
                self.last = None;
                let delay = self.backoff.next_delay();
                self.retry_at = Some(monotonic + delay);
                Err(err)
            }
        }
    }

    /// Whether the IPC socket to Discord is open right now. The settings page shows
    /// "connected" or "Discord is not running" from this; it is not an error either way.
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Clears the activity and closes the connection.
    pub fn shutdown(&mut self) {
        if self.connected {
            let _ = self.backend.clear_activity();
            self.backend.close();
            self.connected = false;
        }
        self.last = None;
    }
}

/// A running presence worker. Dropping it (or `shutdown`) clears the activity and stops
/// the thread.
#[derive(Debug)]
pub struct PresenceHandle {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    connected: Arc<AtomicBool>,
}

impl PresenceHandle {
    /// Whether the worker currently has Discord on the other end. False both while
    /// Discord is not running and between a dropped socket and the next retry.
    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }

    /// Stops the worker and waits for its thread. Idempotent.
    pub fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::warn!("the Discord presence thread panicked");
        }
    }
}

impl Drop for PresenceHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Starts the presence worker on its own thread. The first connection attempt happens
/// there, so Discord being absent does not delay app start.
pub fn start(
    player: Arc<dyn Player>,
    backend: Box<dyn PresenceBackend>,
    config: PresenceConfig,
) -> Result<PresenceHandle, std::io::Error> {
    let updates = player.subscribe();
    let initial = player.state();
    let mut service = PresenceService::new(backend, config);
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = Arc::clone(&stop);
    let connected = Arc::new(AtomicBool::new(false));
    let thread_connected = Arc::clone(&connected);

    let thread = thread::Builder::new()
        .name("dunlin-presence".to_string())
        .spawn(move || {
            let push = |state: &PlayerState, service: &mut PresenceService| {
                if let Err(err) = service.observe(state, SystemTime::now(), Instant::now()) {
                    tracing::debug!(%err, "Discord presence update failed");
                }
                // Published after every push, so the settings page can tell "Discord is
                // not running" from "connected" without reaching into the thread.
                thread_connected.store(service.is_connected(), Ordering::Relaxed);
            };
            push(&initial, &mut service);
            while !thread_stop.load(Ordering::Relaxed) {
                match updates.recv_timeout(POLL) {
                    Ok(state) => push(&state, &mut service),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
            service.shutdown();
            thread_connected.store(false, Ordering::Relaxed);
            tracing::debug!("the Discord presence worker stopped");
        })?;

    Ok(PresenceHandle {
        stop,
        thread: Some(thread),
        connected,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presence::TimestampMode;
    use crate::presence::activity::PresenceActivity;
    use app_core::{PlaybackStatus, TrackDuration};
    use app_fakes::FakePlayer;
    use std::sync::Mutex;

    #[derive(Debug, Default)]
    struct Calls {
        connects: usize,
        activities: Vec<PresenceActivity>,
        clears: usize,
        closes: usize,
    }

    /// A backend that records calls and can refuse to connect.
    #[derive(Clone, Default)]
    struct FakeBackend {
        calls: Arc<Mutex<Calls>>,
        refuse_connect: Arc<AtomicBool>,
        fail_update: Arc<AtomicBool>,
    }

    impl FakeBackend {
        fn calls(&self) -> Calls {
            let guard = match self.calls.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            Calls {
                connects: guard.connects,
                activities: guard.activities.clone(),
                clears: guard.clears,
                closes: guard.closes,
            }
        }

        fn with<T>(&self, f: impl FnOnce(&mut Calls) -> T) -> T {
            let mut guard = match self.calls.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            f(&mut guard)
        }
    }

    impl PresenceBackend for FakeBackend {
        fn connect(&mut self) -> Result<(), PresenceError> {
            self.with(|calls| calls.connects += 1);
            if self.refuse_connect.load(Ordering::Relaxed) {
                return Err(PresenceError::NotConnected("not running".to_string()));
            }
            Ok(())
        }

        fn set_activity(&mut self, activity: &PresenceActivity) -> Result<(), PresenceError> {
            if self.fail_update.load(Ordering::Relaxed) {
                return Err(PresenceError::Update("broken pipe".to_string()));
            }
            self.with(|calls| calls.activities.push(activity.clone()));
            Ok(())
        }

        fn clear_activity(&mut self) -> Result<(), PresenceError> {
            if self.fail_update.load(Ordering::Relaxed) {
                return Err(PresenceError::Update("broken pipe".to_string()));
            }
            self.with(|calls| calls.clears += 1);
            Ok(())
        }

        fn close(&mut self) {
            self.with(|calls| calls.closes += 1);
        }
    }

    fn config() -> PresenceConfig {
        PresenceConfig {
            enabled: true,
            timestamps: TimestampMode::Elapsed,
            ..PresenceConfig::default()
        }
    }

    fn state(status: PlaybackStatus, index: usize, position: u64) -> PlayerState {
        let mut tracks = app_fakes::build_tracks();
        tracks.truncate(3);
        PlayerState {
            queue: tracks,
            queue_index: Some(index),
            status,
            position: TrackDuration::from_secs(position),
            ..PlayerState::default()
        }
    }

    fn service(backend: &FakeBackend) -> PresenceService {
        PresenceService::new(Box::new(backend.clone()), config())
    }

    #[test]
    fn the_first_playing_snapshot_connects_and_sets_the_activity() {
        let backend = FakeBackend::default();
        let mut service = service(&backend);
        service
            .observe(
                &state(PlaybackStatus::Playing, 0, 0),
                SystemTime::now(),
                Instant::now(),
            )
            .unwrap();

        let calls = backend.calls();
        assert_eq!(calls.connects, 1);
        assert_eq!(calls.activities.len(), 1);
    }

    #[test]
    fn an_unchanged_activity_is_not_sent_again() {
        let backend = FakeBackend::default();
        let mut service = service(&backend);
        let now = SystemTime::now();
        let monotonic = Instant::now();
        let playing = state(PlaybackStatus::Playing, 0, 10);
        service.observe(&playing, now, monotonic).unwrap();
        service.observe(&playing, now, monotonic).unwrap();
        assert_eq!(backend.calls().activities.len(), 1);
    }

    #[test]
    fn a_track_change_sends_a_new_activity() {
        let backend = FakeBackend::default();
        let mut service = service(&backend);
        let now = SystemTime::now();
        let monotonic = Instant::now();
        service
            .observe(&state(PlaybackStatus::Playing, 0, 0), now, monotonic)
            .unwrap();
        service
            .observe(&state(PlaybackStatus::Playing, 1, 0), now, monotonic)
            .unwrap();

        let activities = backend.calls().activities;
        assert_eq!(activities.len(), 2);
        assert_ne!(activities[0].details, activities[1].details);
    }

    #[test]
    fn pausing_clears_the_activity() {
        let backend = FakeBackend::default();
        let mut service = service(&backend);
        let now = SystemTime::now();
        let monotonic = Instant::now();
        service
            .observe(&state(PlaybackStatus::Playing, 0, 0), now, monotonic)
            .unwrap();
        service
            .observe(&state(PlaybackStatus::Paused, 0, 0), now, monotonic)
            .unwrap();
        assert_eq!(backend.calls().clears, 1);
    }

    #[test]
    fn discord_not_running_is_retried_with_backoff() {
        let backend = FakeBackend::default();
        backend.refuse_connect.store(true, Ordering::Relaxed);
        let mut service = service(&backend);
        let now = SystemTime::now();
        let monotonic = Instant::now();
        let playing = state(PlaybackStatus::Playing, 0, 0);

        assert!(service.observe(&playing, now, monotonic).is_err());
        assert_eq!(backend.calls().connects, 1);

        // Too soon: no second attempt.
        assert!(service.observe(&playing, now, monotonic).is_ok());
        assert_eq!(backend.calls().connects, 1);

        // After the delay: it tries again, and succeeds once Discord is up.
        backend.refuse_connect.store(false, Ordering::Relaxed);
        service
            .observe(&playing, now, monotonic + Duration::from_secs(600))
            .unwrap();
        let calls = backend.calls();
        assert_eq!(calls.connects, 2);
        assert_eq!(calls.activities.len(), 1);
    }

    #[test]
    fn a_failed_update_reconnects_before_the_next_one() {
        let backend = FakeBackend::default();
        let mut service = service(&backend);
        let now = SystemTime::now();
        let monotonic = Instant::now();
        backend.fail_update.store(true, Ordering::Relaxed);
        assert!(
            service
                .observe(&state(PlaybackStatus::Playing, 0, 0), now, monotonic)
                .is_err()
        );

        backend.fail_update.store(false, Ordering::Relaxed);
        service
            .observe(
                &state(PlaybackStatus::Playing, 0, 0),
                now,
                monotonic + Duration::from_secs(600),
            )
            .unwrap();
        let calls = backend.calls();
        assert_eq!(calls.connects, 2);
        assert_eq!(calls.activities.len(), 1);
    }

    #[test]
    fn shutdown_clears_and_closes() {
        let backend = FakeBackend::default();
        let mut service = service(&backend);
        service
            .observe(
                &state(PlaybackStatus::Playing, 0, 0),
                SystemTime::now(),
                Instant::now(),
            )
            .unwrap();
        service.shutdown();

        let calls = backend.calls();
        assert_eq!(calls.clears, 1);
        assert_eq!(calls.closes, 1);
    }

    #[test]
    fn start_follows_the_player_and_shutdown_does_not_hang() {
        let backend = FakeBackend::default();
        let player = Arc::new(FakePlayer::new());
        let mut handle = start(player.clone(), Box::new(backend.clone()), config()).unwrap();

        pollster::block_on(player.load_queue(
            app_fakes::build_tracks(),
            0,
            app_core::PlayContext::None,
            String::new(),
        ))
        .unwrap();
        pollster::block_on(player.play()).unwrap();

        let deadline = Instant::now() + Duration::from_secs(5);
        while backend.calls().activities.is_empty() {
            assert!(Instant::now() < deadline, "no activity reached the backend");
            thread::sleep(Duration::from_millis(10));
        }

        handle.shutdown();
        handle.shutdown();
        assert_eq!(backend.calls().closes, 1);
    }
}
