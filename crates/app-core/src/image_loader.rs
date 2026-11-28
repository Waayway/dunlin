use std::path::PathBuf;

use crate::{BoxFuture, CoreError};

/// Resolves a cover/picture art URL (built from an `ImageId`, see `image_id.rs`) to a
/// local file path, fetching and disk-caching it if needed. The one point of
/// indirection between catalog/library data and a file `app-ui`'s `Cover` component can
/// hand to gpui's image element — UI code never talks to the network directly.
pub trait ImageLoader: Send + Sync {
    fn ensure_cached(&self, url: String) -> BoxFuture<'_, Result<PathBuf, CoreError>>;

    /// How much disk the cache behind this loader currently occupies, for the Storage
    /// section of the settings page. Defaulted to zero so a loader with no cache at all
    /// (the fakes, `NullImageLoader`) does not have to pretend to have one.
    fn cache_usage_bytes(&self) -> u64 {
        0
    }

    /// Changes the cache budget, evicting down to it immediately.
    fn set_cache_limit_bytes(&self, _bytes: u64) -> Result<(), CoreError> {
        Ok(())
    }

    /// Empties the cache. Covers are re-fetched the next time they are shown.
    fn clear_cache(&self) -> Result<(), CoreError> {
        Ok(())
    }

    /// The local file for `url` **if it is already cached**, without fetching anything.
    ///
    /// Synchronous and cheap on purpose: the caller is a desktop integration handing a
    /// `file://` URL to a media widget off the UI thread (see `integrations`'
    /// `ArtUrlSource`), which cannot await and must not trigger a download. `None` means
    /// "not cached", and the caller then falls back to the remote URL.
    fn cached_path(&self, _url: &str) -> Option<PathBuf> {
        None
    }
}
