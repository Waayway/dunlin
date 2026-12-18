use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// Counts the time a byte source's read had to wait for its own buffer to fill — the
/// network running dry, as distinct from the audio sink underrunning. Shared between
/// every stall-capable source (`HttpSource`, `DashSource`) an engine opens, via
/// [`crate::source::stall::StallCounters`], so the numbers survive a track change.
///
/// Two scopes, both kept: *since start* never resets (what a long drive adds up to), and
/// *this track* resets on every [`StallCounters::track_started`] (what just happened).
/// Only the since-start pair crosses to a shell's diagnostics screen today — see
/// `docs/audio-buffering.md` for that scope decision — but both are measured because nothing
/// upstream of this counter knows where the next track's boundary is, so the reset has to
/// happen here or not at all.
#[derive(Default)]
pub struct StallCounters {
    total_stalls: AtomicU64,
    total_waited_ms: AtomicU64,
    track_stalls: AtomicU64,
    track_waited_ms: AtomicU64,
    current_track: Mutex<String>,
}

/// A snapshot of [`StallCounters`], cheap to copy across a thread or an FFI boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StallStats {
    pub total_stalls: u64,
    pub total_waited_ms: u64,
    pub track_stalls: u64,
    pub track_waited_ms: u64,
}

impl StallCounters {
    /// Resets the per-track pair and remembers `track_id` for the next stall's log line.
    /// Called once per track, when the engine reports it has started.
    pub fn track_started(&self, track_id: impl Into<String>) {
        let mut current = self.current_track.lock().unwrap_or_else(|e| e.into_inner());
        *current = track_id.into();
        self.track_stalls.store(0, Ordering::Relaxed);
        self.track_waited_ms.store(0, Ordering::Relaxed);
    }

    /// One source read blocked for `waited` because its buffer was empty. Bumps both
    /// scopes and logs the event — the one place a stall becomes visible without polling.
    pub fn record_stall(&self, waited: Duration) {
        let waited_ms = waited.as_millis().min(u128::from(u64::MAX)) as u64;
        self.total_stalls.fetch_add(1, Ordering::Relaxed);
        self.total_waited_ms.fetch_add(waited_ms, Ordering::Relaxed);
        self.track_stalls.fetch_add(1, Ordering::Relaxed);
        self.track_waited_ms.fetch_add(waited_ms, Ordering::Relaxed);
        let track_id = self
            .current_track
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        tracing::info!(
            track_id,
            waited_ms,
            "source stall: the network buffer ran dry"
        );
    }

    pub fn snapshot(&self) -> StallStats {
        StallStats {
            total_stalls: self.total_stalls.load(Ordering::Relaxed),
            total_waited_ms: self.total_waited_ms.load(Ordering::Relaxed),
            track_stalls: self.track_stalls.load(Ordering::Relaxed),
            track_waited_ms: self.track_waited_ms.load(Ordering::Relaxed),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stall_bumps_both_the_track_and_the_total_scope() {
        let counters = StallCounters::default();
        counters.track_started("t1");
        counters.record_stall(Duration::from_millis(250));
        counters.record_stall(Duration::from_millis(150));

        let stats = counters.snapshot();
        assert_eq!(stats.track_stalls, 2);
        assert_eq!(stats.track_waited_ms, 400);
        assert_eq!(stats.total_stalls, 2);
        assert_eq!(stats.total_waited_ms, 400);
    }

    #[test]
    fn a_new_track_resets_only_the_track_scope() {
        let counters = StallCounters::default();
        counters.track_started("t1");
        counters.record_stall(Duration::from_millis(500));

        counters.track_started("t2");
        let stats = counters.snapshot();
        assert_eq!(stats.track_stalls, 0);
        assert_eq!(stats.track_waited_ms, 0);
        assert_eq!(
            stats.total_stalls, 1,
            "the since-start total must survive a track change"
        );
        assert_eq!(stats.total_waited_ms, 500);

        counters.record_stall(Duration::from_millis(100));
        let stats = counters.snapshot();
        assert_eq!(stats.track_stalls, 1);
        assert_eq!(stats.track_waited_ms, 100);
        assert_eq!(stats.total_stalls, 2);
        assert_eq!(stats.total_waited_ms, 600);
    }
}
