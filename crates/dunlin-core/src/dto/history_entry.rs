use super::Track;

/// One row of the local play history, newest first.
///
/// `id` is the store's own row id: it is what deleting a single row needs, and it is why
/// this is not just a `(Track, timestamp)` pair.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryEntry {
    pub id: i64,
    pub track: Track,
    pub played_at_unix: u64,
    pub listened_secs: u64,
}

impl From<app_core::RecordedPlay> for HistoryEntry {
    fn from(recorded: app_core::RecordedPlay) -> Self {
        Self {
            id: recorded.id,
            played_at_unix: recorded.play.played_at,
            listened_secs: recorded.play.listened_secs,
            track: recorded.play.to_track().into(),
        }
    }
}
