//! Queue-side logic that holds no platform code and no UI: pure state machines the
//! desktop shell drives today and the mobile shells will drive later (master plan
//! section 1, `crates/app-queue`).
//!
//! What lives here so far is the sleep timer (phase 7a). It owns no clock, no timer and
//! no player: the caller ticks it with what it already knows (the time, the current
//! track's remaining time, where the volume slider sits) and carries out the
//! [`SleepAction`] it hands back. That is what makes it testable with a fake clock and
//! no real waiting — see `sleep/tests.rs`.

mod sleep;

pub use sleep::{FADE, SleepAction, SleepMode, SleepTick, SleepTimer, fade_gain, fade_position};
