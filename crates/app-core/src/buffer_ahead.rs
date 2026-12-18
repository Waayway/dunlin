use serde::{Deserialize, Serialize};

/// How far ahead of the speaker the engine keeps the current and next track fetched
/// (D17/phase 22a). `Standard` is exactly the behaviour before this setting existed.
/// `Long` additionally spools the current and next track to a temporary file as fast as
/// the network gives them, so a signal dip longer than the in-memory read-ahead no
/// longer stalls playback — at the cost of using mobile data for a next track that may
/// then be skipped. Mirrors `audio_engine::source::BufferAhead` (`playback`'s
/// `source_factory` is the one place that knows both), the same split
/// `OutputRatePolicy` already has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BufferAhead {
    Standard,
    #[default]
    Long,
}

impl BufferAhead {
    /// The order the settings page shows the two choices in.
    pub const ALL: [Self; 2] = [Self::Standard, Self::Long];

    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::Long => "Long",
        }
    }
}
