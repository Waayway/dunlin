//! The player-state subscription: what a Kotlin `Flow` and a Swift `AsyncStream` are
//! built on. One thread, cancellable, and it always emits once.

mod support;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dunlin_core::dto::{PlaySource, PlaybackStatus, PlayerSnapshot};
use dunlin_core::{Core, PlayerListener};
use support::{ALBUM, SEED, run};

#[derive(Default)]
struct Collector {
    seen: Mutex<Vec<PlayerSnapshot>>,
}

impl Collector {
    fn snapshots(&self) -> Vec<PlayerSnapshot> {
        self.seen.lock().expect("test mutex").clone()
    }
}

impl PlayerListener for Collector {
    fn on_state(&self, snapshot: PlayerSnapshot) {
        self.seen.lock().expect("test mutex").push(snapshot);
    }
}

/// Waits for `predicate` to hold, polling. A real pump thread is running, so this is the
/// one place the suite waits at all — bounded, and it fails rather than hangs.
fn eventually(collector: &Collector, what: &str, predicate: impl Fn(&[PlayerSnapshot]) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if predicate(&collector.snapshots()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out waiting for {what}");
}

#[test]
fn a_subscription_emits_once_immediately_and_again_on_every_change() {
    let core = Arc::new(Core::fake(SEED));
    let collector = Arc::new(Collector::default());
    let mut subscription =
        Core::subscribe(core.clone(), collector.clone()).expect("a thread is available");

    eventually(&collector, "the first snapshot", |seen| !seen.is_empty());
    assert_eq!(collector.snapshots()[0].status, PlaybackStatus::Idle);

    run(core.play(PlaySource::Album {
        id: ALBUM.to_string(),
        start_at: None,
    }))
    .expect("plays");
    eventually(&collector, "the playing snapshot", |seen| {
        seen.iter()
            .any(|snapshot| snapshot.status == PlaybackStatus::Playing)
    });

    subscription.cancel();
    let after_cancel = collector.snapshots().len();
    run(core.pause()).expect("pauses");
    std::thread::sleep(Duration::from_millis(250));
    assert_eq!(
        collector.snapshots().len(),
        after_cancel,
        "a cancelled subscription is silent"
    );
}
