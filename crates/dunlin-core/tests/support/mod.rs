#![allow(
    dead_code,
    reason = "one shared support module, eight test binaries: each uses the part it needs"
)]

//! What the headless suite needs that the crate itself does not export: a recording play
//! reporter, a fake clock, and the few fixture ids the tests name.

use std::sync::Mutex;

use app_core::{Listen, PlayReporter};

/// The Unix second every `Core::fake` in this suite is seeded with. A fixed date in the
/// past, so the sample play history is plausible and still older than anything a test
/// records itself.
pub const SEED: u64 = 1_700_000_000;

/// A track on an ordinary album.
pub const ALBUM: &str = "album-amber-static";
pub const ALBUM_TITLE: &str = "Amber Static";
pub const FIRST_TRACK: &str = "track-amber-static-01";

/// The one fixture album TIDAL flagged AI-generated, and the exact title of one of its
/// tracks — the case decision D4 is written for.
pub const AI_ALBUM: &str = "album-analog-ghosts";
pub const AI_TRACK_TITLE: &str = "Tape Hiss";

/// A [`PlayReporter`] that keeps what it was handed, so a test can assert the scrobble
/// hook fired without a network, an account or a sleep.
#[derive(Debug, Default)]
pub struct RecordingReporter {
    listens: Mutex<Vec<Listen>>,
}

impl RecordingReporter {
    pub fn listens(&self) -> Vec<Listen> {
        self.listens.lock().expect("test mutex").clone()
    }
}

impl PlayReporter for RecordingReporter {
    fn report(&self, listen: Listen) {
        self.listens.lock().expect("test mutex").push(listen);
    }
}

/// `pollster::block_on`, so a test body reads as straight-line code. Nothing in the fake
/// wiring ever awaits anything real, so there is nothing to wait for.
pub fn run<T>(future: impl std::future::Future<Output = T>) -> T {
    pollster::block_on(future)
}
