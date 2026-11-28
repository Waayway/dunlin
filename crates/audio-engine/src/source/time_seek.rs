use super::AudioSource;
use crate::error::AudioError;
use std::time::Duration;

/// A restarted byte stream plus the time its very first frame sits at.
pub struct TimeSeekRestart {
    pub source: Box<dyn AudioSource>,
    /// Where the returned stream begins. The engine discards decoded frames
    /// from here up to the time it actually asked for.
    pub start: Duration,
}

/// Time seeking for sources that cannot be addressed by byte offset.
///
/// A segmented stream (DASH) has no usable byte offsets: segment lengths are
/// only known once each segment has been fetched, so there is nothing to jump
/// to. What it *can* do is start over at a segment boundary. This trait hands
/// the engine a fresh source beginning at the segment that contains a target
/// time, and says where that segment starts, so the engine can discard decoded
/// frames until exactly the time requested.
///
/// Handles are taken from [`AudioSource::time_seek`] *before* the source is
/// moved into a `Decoder` (symphonia owns it from then on), and they are
/// `Send + Sync` so the playback thread can keep one beside the decoder.
pub trait TimeSeekSource: Send + Sync {
    fn restart_at(&self, target: Duration) -> Result<TimeSeekRestart, AudioError>;
}
