use crate::{PlayContext, Quality, TrackDuration, TrackId};

/// One finished (or abandoned-past-threshold) listen, ready to report.
#[derive(Debug, Clone, PartialEq)]
pub struct Listen {
    pub track: TrackId,
    pub quality: Quality,
    pub context: PlayContext,
    pub start_timestamp_ms: u64,
    pub end_timestamp_ms: u64,
    pub start_position: TrackDuration,
    pub end_position: TrackDuration,
}

/// Reports finished listens to TIDAL (or nowhere, for the no-op fake). Fire-and-forget by
/// design, matching tidlers' own `PlaybackReporter::report`: a report should never hold up
/// playback, and a failed report is only worth logging, not surfacing to the UI.
pub trait PlayReporter: Send + Sync {
    fn report(&self, listen: Listen);
}
