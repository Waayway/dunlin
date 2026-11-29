//! The sleep timer: pick a duration (or "end of track"), the music fades out over the
//! last ten seconds and playback pauses. One concern per file, same as the rest of the
//! workspace.

mod fade;
mod mode;
mod timer;

#[cfg(test)]
mod tests;

pub use fade::{FADE, fade_gain, fade_position};
pub use mode::SleepMode;
pub use timer::{SleepAction, SleepTick, SleepTimer};
