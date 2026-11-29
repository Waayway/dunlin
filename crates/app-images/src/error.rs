use thiserror::Error;

/// Why a fetch (real HTTP or a test fake) failed to produce image bytes.
#[derive(Debug, Error, Clone)]
pub enum FetchError {
    #[error("refusing to fetch from a disallowed host: {0}")]
    DisallowedHost(String),
    #[error("refusing to fetch a non-https url: {0}")]
    NotHttps(String),
    #[error("fetch failed: {0}")]
    Request(String),
    #[error("response exceeded the size limit ({0} bytes)")]
    TooLarge(u64),
    /// A non-2xx HTTP status, e.g. a 404 for an image size TIDAL does not serve for
    /// that kind of cover. Treated as a failure rather than success: an unchecked
    /// status previously let a 404's error body be cached and handed to gpui's `img()`
    /// as if it were real image bytes, rendering as a blank box with no fallback.
    #[error("unexpected response status: {0}")]
    BadStatus(u16),
}

/// Every error `ImageLoader::ensure_cached` can produce.
#[derive(Debug, Error, Clone)]
pub enum LoaderError {
    #[error(transparent)]
    Fetch(#[from] FetchError),
    #[error("disk cache error: {0}")]
    Cache(String),
}

impl From<LoaderError> for app_core::CoreError {
    fn from(err: LoaderError) -> Self {
        match err {
            LoaderError::Fetch(FetchError::DisallowedHost(_) | FetchError::NotHttps(_)) => {
                app_core::CoreError::Other(err.to_string())
            }
            LoaderError::Fetch(
                FetchError::Request(_) | FetchError::TooLarge(_) | FetchError::BadStatus(_),
            ) => app_core::CoreError::Network(err.to_string()),
            LoaderError::Cache(_) => app_core::CoreError::Other(err.to_string()),
        }
    }
}
