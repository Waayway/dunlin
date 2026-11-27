use crate::{BoxFuture, CoreError, QualityPreference, ResolvedStream, TrackId};

/// Resolves a track id to a playable stream at (up to) a quality preference. Object-safe
/// for the same reason `Catalog`/`Library` are (see their doc comments): a boxed future
/// tied to `&self`'s lifetime, no RPITIT, so `Arc<dyn StreamResolver>` works.
pub trait StreamResolver: Send + Sync {
    fn resolve(
        &self,
        track: TrackId,
        preference: QualityPreference,
    ) -> BoxFuture<'_, Result<ResolvedStream, CoreError>>;
}
