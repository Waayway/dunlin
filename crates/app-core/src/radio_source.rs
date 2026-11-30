use crate::{BoxFuture, CoreError, Track, TrackId};

/// Where radio **candidates** come from: TIDAL's own radio and mix endpoints for a
/// handful of seed tracks (`tidal-api`), or fixtures (`app-fakes`).
///
/// Candidates only — the seeding and the ranking are ours and live in `app-radio`, which
/// is why this trait is as small as it is. Implementations hand back whatever the
/// endpoints gave, in any order, duplicates and all: the station is what sorts, dedupes
/// and filters.
pub trait RadioSource: Send + Sync {
    /// Candidates for `seeds`, which are track ids from the queue, most recently played
    /// first. An implementation may ask about fewer of them than it was given (each one
    /// is a request); an empty `seeds` list must not produce a request at all.
    fn candidates(&self, seeds: Vec<TrackId>) -> BoxFuture<'_, Result<Vec<Track>, CoreError>>;
}
