use crate::scrobble::error::ScrobbleError;
use crate::scrobble::listen::{Listen, ListenInfo};

/// A scrobbling service. One implementation per service; the tracker, the queue and the
/// worker thread are shared.
///
/// `submit` takes a slice rather than one listen so that Last.fm can send its documented
/// batch of up to 50 in one request; a caller with a single listen passes `&[listen]`.
/// Implementations must be blocking (they run on the worker thread) and must not retry
/// internally: that is the queue's job, which knows the backoff.
pub trait Scrobbler: Send + Sync {
    /// For logs and error messages, e.g. `"ListenBrainz"`.
    fn name(&self) -> &'static str;

    /// How many listens this service accepts in one `submit`.
    fn batch_size(&self) -> usize {
        1
    }

    /// "The user is listening to this right now." Best-effort: a failure is logged and
    /// never queued, because it is worthless a minute later.
    fn now_playing(&self, info: &ListenInfo) -> Result<(), ScrobbleError>;

    /// Submit finished listens. Either the whole batch was accepted or the error says what
    /// to do with it.
    fn submit(&self, listens: &[Listen]) -> Result<(), ScrobbleError>;
}
