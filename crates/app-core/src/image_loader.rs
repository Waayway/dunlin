use std::path::PathBuf;

use crate::{BoxFuture, CoreError};

/// Resolves a cover/picture art URL (built from an `ImageId`, see `image_id.rs`) to a
/// local file path, fetching and disk-caching it if needed. The one point of
/// indirection between catalog/library data and a file `app-ui`'s `Cover` component can
/// hand to gpui's image element — UI code never talks to the network directly.
pub trait ImageLoader: Send + Sync {
    fn ensure_cached(&self, url: String) -> BoxFuture<'_, Result<PathBuf, CoreError>>;
}
