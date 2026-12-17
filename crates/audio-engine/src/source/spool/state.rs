use std::sync::{Condvar, Mutex};

/// State shared between the public `SpoolSource` handle and its background writer
/// thread.
///
/// `[valid_start, valid_end)` is the single contiguous span of the spool file trusted to
/// hold real bytes right now — not "everything ever written": a seek beyond `valid_end`
/// abandons whatever was there before rather than tracking a second span, so a reader
/// can never be served stale or missing bytes as if they were real ones. See
/// `SpoolSource::seek`.
pub(super) struct Shared {
    pub valid_start: u64,
    pub valid_end: u64,
    /// Set by `seek` when the target falls outside the valid span; cleared by the
    /// writer once it has repositioned the inner source there.
    pub pending_seek: Option<u64>,
    pub eof: bool,
    pub error: Option<String>,
    pub closed: bool,
}

impl Shared {
    fn new() -> Self {
        Self {
            valid_start: 0,
            valid_end: 0,
            pending_seek: None,
            eof: false,
            error: None,
            closed: false,
        }
    }
}

pub(super) struct State {
    pub mutex: Mutex<Shared>,
    pub cv: Condvar,
}

impl State {
    pub fn new() -> Self {
        Self {
            mutex: Mutex::new(Shared::new()),
            cv: Condvar::new(),
        }
    }

    pub fn lock(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.mutex.lock().unwrap_or_else(|e| e.into_inner())
    }
}
