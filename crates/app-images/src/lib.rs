mod clock;
#[cfg(test)]
mod concurrency_bench;
mod disk_cache;
mod error;
mod http_fetch;
mod loader;

use std::path::PathBuf;
use std::sync::Arc;

use app_core::{BoxFuture, CoreError};

pub use clock::{Clock, SystemClock};
pub use disk_cache::DiskCache;
pub use error::{FetchError, LoaderError};
pub use http_fetch::{HttpFetch, ReqwestFetch};
pub use loader::ImageLoader;

/// An `app_core::ImageLoader` that always reports itself unavailable, never touching
/// disk. The fallback when the real on-disk cache directory can't even be created
/// (e.g. a read-only filesystem) — `Cover` keeps its gradient placeholder rather than
/// the app panicking or refusing to start.
pub struct NullImageLoader;

impl app_core::ImageLoader for NullImageLoader {
    fn ensure_cached(&self, _url: String) -> BoxFuture<'_, Result<PathBuf, CoreError>> {
        Box::pin(async {
            Err(CoreError::Unavailable(
                "image cache unavailable".to_string(),
            ))
        })
    }
}

/// TIDAL's cover/picture CDN: the only host `real_loader`'s fetcher allows.
pub const DEFAULT_ALLOWED_HOST: &str = "resources.tidal.com";

const DEFAULT_MAX_CACHE_BYTES: u64 = 500 * 1024 * 1024;
/// `concurrency_bench::concurrency_scaling_benchmark` measured request throughput
/// scaling roughly linearly from 4 through 16 concurrent fetches against a CDN-like
/// 50ms-per-request server (no plateau observed yet at 16) — see the phase-5a report
/// for the real numbers. 10 sits in the middle of that benchmark's useful range: a
/// large jump from the previous default of 4 (which seriously under-used a fast
/// connection) without opening so many simultaneous connections that a real,
/// possibly-throttling CDN or a modest uplink becomes the next bottleneck instead.
const DEFAULT_MAX_CONCURRENT_FETCHES: usize = 10;

/// Production entry point: `ReqwestFetch` restricted to `resources.tidal.com`, an
/// on-disk LRU cache under the platform cache dir (`directories::ProjectDirs`, same
/// crate `app-store` uses for its own app-data dir), capped at 500 MB.
pub fn real_loader(
    qualifier: &str,
    organization: &str,
    application: &str,
) -> std::io::Result<ImageLoader> {
    real_loader_with_limit(
        qualifier,
        organization,
        application,
        DEFAULT_MAX_CACHE_BYTES,
    )
}

/// As [`real_loader`], but with the budget the user set (`app_settings::Settings`'s
/// `image_cache_mb`) instead of the built-in default, so the first cached cover of the
/// run already respects it.
pub fn real_loader_with_limit(
    qualifier: &str,
    organization: &str,
    application: &str,
    max_cache_bytes: u64,
) -> std::io::Result<ImageLoader> {
    let cache_dir = directories::ProjectDirs::from(qualifier, organization, application)
        .map(|dirs| dirs.cache_dir().join("images"))
        .unwrap_or_else(|| std::env::temp_dir().join(application).join("images"));
    let cache = DiskCache::new(cache_dir, max_cache_bytes, Arc::new(SystemClock))?;
    let fetch = Arc::new(ReqwestFetch::new([DEFAULT_ALLOWED_HOST.to_string()]));
    Ok(ImageLoader::new(
        fetch,
        cache,
        DEFAULT_MAX_CONCURRENT_FETCHES,
    ))
}
