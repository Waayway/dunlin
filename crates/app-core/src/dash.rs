use std::time::Duration;

/// How a DASH representation addresses its media segments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DashSegments {
    /// Already-expanded URLs, in play order.
    Urls(Vec<String>),
    /// A `$Number$` template, walked from `start_number` for `count` segments
    /// (what TIDAL's hi-res manifests carry).
    Template {
        template: String,
        start_number: u32,
        count: u32,
    },
}

/// A hi-res (DASH) stream as the manifest describes it: an init segment, the
/// media segments, and how long each of them lasts.
///
/// The durations are what makes seeking possible — a segmented stream has no
/// byte offsets to jump to, so a seek has to be expressed as "restart at the
/// segment holding time `t`". `audio_engine::source::DashStream` is the same
/// description one layer down; `playback`'s `source_factory` maps one to the
/// other, as it already does for [`crate::ReplayGainTags`], so neither crate
/// has to depend on the other.
#[derive(Debug, Clone, PartialEq)]
pub struct DashStream {
    pub init_url: String,
    pub segments: DashSegments,
    /// One entry per media segment, in play order. Empty when the manifest
    /// carried no timeline: such a stream plays start to finish but cannot be
    /// seeked.
    pub segment_durations: Vec<Duration>,
    pub total_duration: Option<Duration>,
    pub sample_rate: Option<u32>,
}
