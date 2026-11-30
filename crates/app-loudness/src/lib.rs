//! The measured-loudness cache: what EBU R128 integrated loudness the player measured
//! for a track, so the *next* play can level it instead of measuring it again.
//!
//! Implements `app_core::LoudnessCache` twice — [`FileCache`] under the platform cache
//! directory and [`MemoryCache`] for tests, `--fake` mode and any machine with nowhere to
//! write — and nothing else: the measurement itself is `audio-engine`'s
//! (`audio_engine::loudness`), the decision about which gain to apply is `audio-engine`'s
//! too, and the user's target lives in `app-settings`.
//!
//! Deliberately not part of `app-settings`: these are derived measurements, not the
//! user's choices. They are disposable (throwing the file away costs one re-measurement
//! per track), they are not migrated, and they live under the *cache* directory, which a
//! cleaner may empty at any time — none of which is true of a settings file.

mod error;
mod file_cache;
mod memory_cache;

pub use error::LoudnessCacheError;
pub use file_cache::{FileCache, cache_path};
pub use memory_cache::MemoryCache;

use std::sync::Arc;

use app_core::{LoudnessCache, NoLoudnessCache};

/// The cache the real app uses: the file under the platform cache directory, or — if
/// there is no cache directory, or it cannot be read — one that remembers nothing, so a
/// read-only home directory costs leveling accuracy on the first play of each track
/// rather than breaking playback.
pub fn real_cache(
    qualifier: &str,
    organization: &str,
    application: &str,
) -> Arc<dyn LoudnessCache> {
    match FileCache::open(qualifier, organization, application) {
        Ok(cache) => Arc::new(cache),
        Err(error) => {
            tracing::warn!(%error, "no loudness cache: tracks will be measured on every play");
            Arc::new(NoLoudnessCache)
        }
    }
}
