pub(crate) mod dash;
mod file;
mod http;
mod memory;
mod retry;
mod spool;
mod stall;
mod time_seek;

pub use dash::{DashSegments, DashSource, DashSourceConfig, DashStream};
pub use file::FileSource;
pub use http::{HttpSource, HttpSourceConfig};
pub use memory::MemorySource;
pub use retry::RetryPolicy;
pub use spool::{
    BufferAhead, Promotion, SpoolConfig, SpoolSource, spool_if_configured, wipe_spool_dir,
};
pub use stall::{StallCounters, StallStats};
pub use time_seek::{TimeSeekRestart, TimeSeekSource};

use std::io::{Read, Seek};
use std::sync::Arc;
use symphonia::core::io::MediaSource;

/// A seekable byte source for the decoder. Mirrors symphonia's `MediaSource`
/// shape so any `AudioSource` can be fed straight into the decoder.
pub trait AudioSource: Read + Seek + Send + Sync {
    /// Total length in bytes, if known in advance.
    fn byte_len(&self) -> Option<u64>;

    /// Whether `Seek` actually works on this source (a plain HTTP stream
    /// against a server that ignores `Range` is not seekable).
    fn is_seekable(&self) -> bool;

    /// Time-seek capability, for a source whose bytes cannot be addressed by
    /// offset at all (DASH). `None` by default: a byte-seekable source is
    /// seeked through `Seek`, and a stream that is neither leaves `Engine`'s
    /// seek reporting an error, as it always has.
    ///
    /// Taken by the engine *before* the source is handed to a `Decoder`, which
    /// owns it from then on.
    fn time_seek(&self) -> Option<Arc<dyn TimeSeekSource>> {
        None
    }
}

impl MediaSource for Box<dyn AudioSource> {
    fn is_seekable(&self) -> bool {
        self.as_ref().is_seekable()
    }

    fn byte_len(&self) -> Option<u64> {
        self.as_ref().byte_len()
    }
}
