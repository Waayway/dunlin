use serde::{Deserialize, Serialize};

/// One cached track, as held in the index. `file_name` is the hashed name under the
/// cache directory (see [`crate::key::file_name`]); nothing here is a title.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct CacheEntry {
    pub file_name: String,
    pub size: u64,
    pub quality: String,
    /// A logical clock, not wall time: bumped on every hit and on promotion, so LRU
    /// order is exact and deterministic to test without a clock to inject.
    pub last_used: u64,
}
