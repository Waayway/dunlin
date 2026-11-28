use crate::{BoxFuture, CoreError, Lyrics, TrackId};

/// Lyrics for a track. Same object-safe shape as `Catalog`/`Library` (owned id in, boxed
/// future tied to `&self` out), so the UI holds it as `Arc<dyn LyricsProvider>`.
///
/// `Ok(None)` means *this track has no lyrics* — a normal answer, not a failure. An
/// `Err` is reserved for a call that could not be made or understood.
pub trait LyricsProvider: Send + Sync {
    fn lyrics(&self, id: TrackId) -> BoxFuture<'_, Result<Option<Lyrics>, CoreError>>;
}
