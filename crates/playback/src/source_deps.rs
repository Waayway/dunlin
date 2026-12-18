use std::path::Path;
use std::sync::Arc;

use audio_engine::source::StallCounters;

use crate::audio_cache_cell::AudioCacheCell;
use crate::buffer_ahead_cell::BufferAheadCell;

/// The player-lifetime pieces every stream resolve needs beyond the stream itself:
/// where a spooled source writes and how far ahead to keep it (phase 22a), and the
/// local track cache it may read from or write into (phase 22b). Bundled so
/// `load.rs`'s functions, `queue_ops::Ops` and `events::Deps` each carry one field
/// instead of four that always travel together.
pub(crate) struct SourceDeps<'a> {
    pub(crate) stall: &'a Arc<StallCounters>,
    pub(crate) spool_dir: &'a Path,
    pub(crate) buffer_ahead: &'a BufferAheadCell,
    pub(crate) audio_cache: &'a Arc<audio_cache::AudioCache>,
    pub(crate) audio_cache_enabled: &'a AudioCacheCell,
}
