//! A `Scrobbler` that records what it was asked to do, for tests of the shared pipeline.

use std::collections::VecDeque;
use std::sync::Mutex;

use crate::scrobble::error::ScrobbleError;
use crate::scrobble::listen::{Listen, ListenInfo};
use crate::scrobble::scrobbler::Scrobbler;

#[derive(Default)]
struct Recorded {
    now_playing: Vec<ListenInfo>,
    submitted: Vec<Listen>,
    submit_failures: VecDeque<ScrobbleError>,
    now_playing_failure: Option<ScrobbleError>,
}

/// Records calls, and can be told to fail the next submissions.
#[derive(Default)]
pub struct RecordingScrobbler {
    recorded: Mutex<Recorded>,
    batch_size: usize,
}

impl RecordingScrobbler {
    pub fn new() -> Self {
        Self {
            recorded: Mutex::new(Recorded::default()),
            batch_size: 1,
        }
    }

    pub fn with_batch_size(batch_size: usize) -> Self {
        Self {
            recorded: Mutex::new(Recorded::default()),
            batch_size,
        }
    }

    /// The next `submit` fails with this error; later ones succeed.
    pub fn fail_next(&self, error: ScrobbleError) {
        self.lock().submit_failures.push_back(error);
    }

    pub fn fail_now_playing(&self, error: ScrobbleError) {
        self.lock().now_playing_failure = Some(error);
    }

    pub fn now_playing_count(&self) -> usize {
        self.lock().now_playing.len()
    }

    pub fn submitted(&self) -> Vec<Listen> {
        self.lock().submitted.clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Recorded> {
        match self.recorded.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

impl Scrobbler for RecordingScrobbler {
    fn name(&self) -> &'static str {
        "recording"
    }

    fn batch_size(&self) -> usize {
        self.batch_size
    }

    fn now_playing(&self, info: &ListenInfo) -> Result<(), ScrobbleError> {
        let mut recorded = self.lock();
        recorded.now_playing.push(info.clone());
        match recorded.now_playing_failure.take() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn submit(&self, listens: &[Listen]) -> Result<(), ScrobbleError> {
        let mut recorded = self.lock();
        if let Some(error) = recorded.submit_failures.pop_front() {
            return Err(error);
        }
        recorded.submitted.extend_from_slice(listens);
        Ok(())
    }
}
