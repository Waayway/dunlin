use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

/// What a running scrobble worker has in hand, for the settings page: how many listens
/// are still waiting and when one was last accepted.
///
/// Two atomics rather than a lock because the worker writes them on its own thread after
/// every flush and the UI reads them while drawing: a reader must never be able to block
/// the thread that is talking to the network.
#[derive(Debug, Default)]
pub struct ScrobbleStats {
    queued: AtomicUsize,
    /// Unix seconds of the last accepted submission; 0 means "none this install".
    last_submitted_unix: AtomicU64,
}

impl ScrobbleStats {
    pub fn new() -> Self {
        Self::default()
    }

    /// How many listens are waiting on disk.
    pub fn queued(&self) -> usize {
        self.queued.load(Ordering::Relaxed)
    }

    /// When the service last accepted a listen, if it has this install.
    pub fn last_submitted(&self) -> Option<SystemTime> {
        match self.last_submitted_unix.load(Ordering::Relaxed) {
            0 => None,
            secs => Some(SystemTime::UNIX_EPOCH + Duration::from_secs(secs)),
        }
    }

    pub(crate) fn set_queued(&self, queued: usize) {
        self.queued.store(queued, Ordering::Relaxed);
    }

    pub(crate) fn record_submission(&self, at: SystemTime) {
        let secs = at
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|since| since.as_secs())
            .unwrap_or(0);
        self.last_submitted_unix.store(secs, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_worker_has_nothing_queued_and_has_never_submitted() {
        let stats = ScrobbleStats::new();
        assert_eq!(stats.queued(), 0);
        assert_eq!(stats.last_submitted(), None);
    }

    #[test]
    fn the_queue_length_and_the_last_submission_are_readable_back() {
        let stats = ScrobbleStats::new();
        stats.set_queued(3);
        let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        stats.record_submission(at);

        assert_eq!(stats.queued(), 3);
        assert_eq!(stats.last_submitted(), Some(at));
    }

    #[test]
    fn a_pre_epoch_clock_reads_as_never_rather_than_panicking() {
        let stats = ScrobbleStats::new();
        stats.record_submission(SystemTime::UNIX_EPOCH - Duration::from_secs(10));
        assert_eq!(stats.last_submitted(), None);
    }
}
