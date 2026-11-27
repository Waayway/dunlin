mod file;
mod http;
mod memory;

pub use file::FileSource;
pub use http::{HttpSource, HttpSourceConfig};
pub use memory::MemorySource;

use std::io::{Read, Seek};
use symphonia::core::io::MediaSource;

/// A seekable byte source for the decoder. Mirrors symphonia's `MediaSource`
/// shape so any `AudioSource` can be fed straight into the decoder.
pub trait AudioSource: Read + Seek + Send + Sync {
    /// Total length in bytes, if known in advance.
    fn byte_len(&self) -> Option<u64>;

    /// Whether `Seek` actually works on this source (a plain HTTP stream
    /// against a server that ignores `Range` is not seekable).
    fn is_seekable(&self) -> bool;
}

impl MediaSource for Box<dyn AudioSource> {
    fn is_seekable(&self) -> bool {
        self.as_ref().is_seekable()
    }

    fn byte_len(&self) -> Option<u64> {
        self.as_ref().byte_len()
    }
}
