//! Queue-side logic that holds no platform code and no UI: pure state machines the
//! desktop shell drives today and the mobile shells will drive later (master plan
//! section 1, `crates/app-queue`).
//!
//! The sleep timer (phase 7a) owns no clock, no timer and no player: the caller ticks it
//! with what it already knows (the time, the current track's remaining time, where the
//! volume slider sits) and carries out the [`SleepAction`] it hands back. That is what
//! makes it testable with a fake clock and no real waiting — see `sleep/tests.rs`.
//!
//! The shuffle (phase 7c) is the same kind of thing: [`shuffle_order`] is a function from
//! a list of tracks, a [`app_core::ShuffleMode`] and a seed to a play order, with no
//! queue, no randomness of its own and no state. `playback`'s `Queue` is what holds the
//! order it returns and decides when to ask for a new one.

mod shuffle;
mod sleep;

pub use shuffle::{next_seed, shuffle_order, shuffle_order_from};
pub use sleep::{FADE, SleepAction, SleepMode, SleepTick, SleepTimer, fade_gain, fade_position};
