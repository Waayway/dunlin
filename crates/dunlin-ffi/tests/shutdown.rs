//! Dropping a core takes its threads with it.
//!
//! The FFI's runtime used to be shut down with `shutdown_background()`, which returns at
//! once and leaves the worker threads to wind down whenever they like. That is invisible
//! on a desktop that exits a moment later, and it is not invisible on a phone: a shell
//! that rebuilds its core (the backend switch, a logout, a process the system keeps alive
//! between activities) would accumulate a runtime's worth of threads every time. So the
//! contract is now "dropping the core waits for its work, with a bound" — `runtime.rs`'s
//! own tests cover the waiting and the bound; this file covers the threads.
//!
//! Threads are counted through `/proc/self/task/*/comm`, which is Linux and Android only —
//! the two platforms this library is built for that can run a test at all. There is no
//! portable way to ask std how many threads a process has.

use std::time::{Duration, Instant};

use dunlin_ffi::DunlinCore;

/// The thread name `CoreRuntime` gives its workers.
const THREAD_NAME: &str = "dunlin-ffi";

/// How long the count is allowed to take to come back down. Not zero: `Runtime::
/// shutdown_timeout` returning means tokio has finished its own shutdown, and on this
/// host the last worker's OS thread is occasionally still listed for a millisecond or two
/// after that (measured: 7 of 25 runs with no wait at all). A second is three orders of
/// magnitude more than that and still nowhere near the "threads stay for the life of the
/// process" behaviour this test exists to rule out.
const GRACE: Duration = Duration::from_secs(1);

fn runtime_threads() -> usize {
    let Ok(entries) = std::fs::read_dir("/proc/self/task") else {
        return 0;
    };
    entries
        .filter_map(Result::ok)
        .filter(|entry| {
            std::fs::read_to_string(entry.path().join("comm"))
                .map(|comm| comm.trim() == THREAD_NAME)
                .unwrap_or(false)
        })
        .count()
}

/// Waits for the count to reach `wanted`; returns what it last saw.
fn settle_to(wanted: usize) -> usize {
    let deadline = Instant::now() + GRACE;
    loop {
        let seen = runtime_threads();
        if seen == wanted || Instant::now() >= deadline {
            return seen;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// One test, two phases, deliberately: the thread count is a property of the *process*, so
/// a second test asserting on it in parallel would be measuring this one's cores as well.
/// (Not hypothetical — it is what the first version of this file did.)
#[test]
fn a_cores_runtime_threads_do_not_outlive_it() {
    let before = runtime_threads();
    let core = DunlinCore::fake(7).expect("a fake core");
    // Enough work to be sure the workers really started: a multi-threaded runtime spawns
    // its threads lazily.
    pollster::block_on(core.home()).expect("the fake home feed");
    let during = runtime_threads();
    assert!(
        during > before,
        "the runtime never started a thread (before {before}, during {during})"
    );

    drop(core);
    let after = settle_to(before);
    assert_eq!(
        after,
        before,
        "{} runtime thread(s) outlived the core by more than {GRACE:?}",
        after.saturating_sub(before)
    );

    // And again, ten times over: a shell that rebuilds its core must not climb.
    for seed in 0..10u64 {
        let core = DunlinCore::fake(seed).expect("a fake core");
        pollster::block_on(core.home()).expect("the fake home feed");
    }
    assert_eq!(
        settle_to(before),
        before,
        "building and dropping ten cores left threads behind"
    );
}
