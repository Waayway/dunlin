mod clock;
#[cfg(test)]
mod concurrency_bench;
mod disk_cache;
mod error;
mod http_fetch;
mod loader;

use std::path::{Path, PathBuf};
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
    real_loader_in(
        &desktop_cache_dir(qualifier, organization, application),
        max_cache_bytes,
    )
}

/// As [`real_loader_with_limit`], but told where to put the cache instead of working it
/// out from desktop conventions.
///
/// This is the constructor a phone uses. Android gives an app exactly one cache directory
/// (`Context.getCacheDir()`) and no `XDG_CACHE_HOME`, `~/Library/Caches` or
/// `%LOCALAPPDATA%` for `directories::ProjectDirs` to find — it would answer a path
/// outside the app sandbox, and the first write would fail with `EACCES`. The covers go
/// in `<cache_dir>/images`, the same leaf the desktop uses, so a cache directory shared
/// with other app data stays legible.
///
/// `cache_dir` is where the *cache lives*, not the image directory itself; passing the
/// same directory twice is therefore harmless.
pub fn real_loader_in(cache_dir: &Path, max_cache_bytes: u64) -> std::io::Result<ImageLoader> {
    let cache = DiskCache::new(
        cache_dir.join("images"),
        max_cache_bytes,
        Arc::new(SystemClock),
    )?;
    let fetch = Arc::new(ReqwestFetch::new([DEFAULT_ALLOWED_HOST.to_string()]));
    Ok(ImageLoader::new(
        fetch,
        cache,
        DEFAULT_MAX_CONCURRENT_FETCHES,
    ))
}

/// Where a desktop keeps its cover cache. Unchanged behaviour, lifted out of
/// [`real_loader_with_limit`] so the dir-taking constructor is the one both roads lead
/// to: the desktop resolves a path and then calls exactly what Android calls.
fn desktop_cache_dir(qualifier: &str, organization: &str, application: &str) -> PathBuf {
    directories::ProjectDirs::from(qualifier, organization, application)
        .map(|dirs| dirs.cache_dir().to_path_buf())
        .unwrap_or_else(|| std::env::temp_dir().join(application))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dir-taking constructor is the one a phone calls: it must use the directory it
    /// is handed and nothing else. Each test gets its own `TempDir`, so two of them
    /// running concurrently cannot share an LRU directory.
    #[test]
    fn the_cache_goes_under_the_directory_it_was_given() {
        let dir = tempfile::tempdir().expect("a temp dir");
        let loader = real_loader_in(dir.path(), 1024).expect("a loader");
        drop(loader);
        assert!(
            dir.path().join("images").is_dir(),
            "the images directory was not created under the given cache dir"
        );
    }

    #[test]
    fn two_loaders_in_different_directories_do_not_share_a_cache() {
        let one = tempfile::tempdir().expect("a temp dir");
        let two = tempfile::tempdir().expect("a temp dir");
        let _first = real_loader_in(one.path(), 1024).expect("a loader");
        let _second = real_loader_in(two.path(), 1024).expect("a loader");
        assert_ne!(one.path().join("images"), two.path().join("images"));
        assert!(one.path().join("images").is_dir());
        assert!(two.path().join("images").is_dir());
    }

    /// A directory that cannot be created is reported, not panicked on: on a phone this
    /// is the difference between "no covers" and "the app will not start".
    #[test]
    fn an_unusable_directory_is_an_error() {
        let dir = tempfile::tempdir().expect("a temp dir");
        let file = dir.path().join("not-a-directory");
        std::fs::write(&file, b"").expect("a file");
        assert!(real_loader_in(&file, 1024).is_err());
    }
}
