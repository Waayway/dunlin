use crate::source::retry::RetryPolicy;
use std::time::Duration;

/// Tuning for [`super::DashSource`]: how long one segment request may block,
/// how far ahead the fetch thread may run, and how it resumes a segment whose
/// request failed.
#[derive(Debug, Clone, Copy)]
pub struct DashSourceConfig {
    /// Per-request timeout, so one stalled segment never wedges playback.
    pub timeout: Duration,
    /// How many whole segments may sit fetched-but-unread. This is the memory
    /// bound: a hi-res FLAC segment is a few hundred KB, so a window of a few
    /// segments is ~1 MB, not a whole track.
    pub prefetch_segments: usize,
    /// How a dropped connection is resumed: backoff between retries and the total
    /// budget before the stream fails. See [`RetryPolicy`].
    pub retry: RetryPolicy,
}

impl Default for DashSourceConfig {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(10),
            prefetch_segments: 3,
            retry: RetryPolicy::default(),
        }
    }
}
