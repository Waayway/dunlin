use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use app_core::{BoxFuture, CoreError};
use async_lock::Semaphore;
use futures::FutureExt;
use futures::future::Shared;

use crate::disk_cache::DiskCache;
use crate::error::LoaderError;
use crate::http_fetch::HttpFetch;

type FetchResult = Result<PathBuf, LoaderError>;
type SharedFetch = Shared<BoxFuture<'static, FetchResult>>;

/// Resolves an image URL to a local file, fetching through `HttpFetch` and caching on
/// disk via `DiskCache`. Two callers asking for the same URL at the same time share one
/// fetch (`inflight`); the number of fetches actually in flight across all URLs is
/// capped by `concurrency`.
pub struct ImageLoader {
    fetch: Arc<dyn HttpFetch>,
    cache: Arc<DiskCache>,
    concurrency: Arc<Semaphore>,
    inflight: Mutex<HashMap<String, SharedFetch>>,
}

impl ImageLoader {
    pub fn new(fetch: Arc<dyn HttpFetch>, cache: DiskCache, max_concurrent_fetches: usize) -> Self {
        Self {
            fetch,
            cache: Arc::new(cache),
            concurrency: Arc::new(Semaphore::new(max_concurrent_fetches.max(1))),
            inflight: Mutex::new(HashMap::new()),
        }
    }

    /// Timed `queued -> (fetched -> on disk ->) ready to show`, all at debug level
    /// under this module's target (`app_images::loader`) — `RUST_LOG=app_images=debug`
    /// shows the real numbers for a session. The fetched/on-disk pair only fires for a
    /// caller that actually starts (or joins) a fetch; a cache hit skips straight from
    /// queued to ready.
    async fn ensure_cached_inner(&self, url: String) -> FetchResult {
        let queued_at = Instant::now();
        tracing::debug!(url = %url, "image queued");
        if let Some(path) = self.cache.get(&url) {
            tracing::debug!(
                url = %url,
                elapsed_ms = queued_at.elapsed().as_millis(),
                "image ready to show (already on disk)"
            );
            return Ok(path);
        }

        let shared = self.join_or_start_fetch(url.clone());
        let result = shared.await;
        // The entry only needs to live until the fetch it names settles; once it has,
        // a later cache miss for the same URL starts a fresh fetch (there is nothing
        // left to join).
        self.inflight
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&url);
        if result.is_ok() {
            tracing::debug!(
                url = %url,
                elapsed_ms = queued_at.elapsed().as_millis(),
                "image ready to show"
            );
        }
        result
    }

    fn join_or_start_fetch(&self, url: String) -> SharedFetch {
        let mut inflight = self.inflight.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = inflight.get(&url) {
            return existing.clone();
        }

        let fetch = self.fetch.clone();
        let cache = self.cache.clone();
        let concurrency = self.concurrency.clone();
        let url_for_task = url.clone();
        let queued_at = Instant::now();
        let task: BoxFuture<'static, FetchResult> = Box::pin(async move {
            let _permit = concurrency.acquire_arc().await;
            let fetch_started = Instant::now();
            tracing::debug!(
                url = %url_for_task,
                waited_for_slot_ms = queued_at.elapsed().as_millis(),
                "image fetch started"
            );
            let bytes = fetch.fetch(url_for_task.clone()).await?;
            tracing::debug!(
                url = %url_for_task,
                fetch_ms = fetch_started.elapsed().as_millis(),
                bytes = bytes.len(),
                "image fetched"
            );
            let path = cache
                .put(&url_for_task, &bytes)
                .map_err(|err| LoaderError::Cache(err.to_string()))?;
            tracing::debug!(
                url = %url_for_task,
                total_ms = queued_at.elapsed().as_millis(),
                "image on disk"
            );
            Ok(path)
        });
        let shared = task.shared();
        inflight.insert(url, shared.clone());
        shared
    }
}

impl app_core::ImageLoader for ImageLoader {
    fn ensure_cached(&self, url: String) -> BoxFuture<'_, Result<PathBuf, CoreError>> {
        Box::pin(async move { self.ensure_cached_inner(url).await.map_err(CoreError::from) })
    }

    fn cache_usage_bytes(&self) -> u64 {
        self.cache.usage_bytes()
    }

    fn set_cache_limit_bytes(&self, bytes: u64) -> Result<(), CoreError> {
        self.cache
            .set_max_bytes(bytes)
            .map_err(|err| CoreError::Unavailable(err.to_string()))
    }

    fn clear_cache(&self) -> Result<(), CoreError> {
        self.cache
            .clear()
            .map_err(|err| CoreError::Unavailable(err.to_string()))
    }

    fn cached_path(&self, url: &str) -> Option<PathBuf> {
        self.cache.get(url)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::SystemTime;

    use super::*;
    use crate::clock::Clock;
    use crate::error::FetchError;

    struct FixedClock;
    impl Clock for FixedClock {
        fn now(&self) -> SystemTime {
            SystemTime::UNIX_EPOCH
        }
    }

    struct CountingFetch {
        calls: AtomicUsize,
        bytes: Vec<u8>,
    }

    impl HttpFetch for CountingFetch {
        fn fetch(&self, _url: String) -> BoxFuture<'_, Result<Vec<u8>, FetchError>> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let bytes = self.bytes.clone();
            Box::pin(async move { Ok(bytes) })
        }
    }

    struct FailingFetch;
    impl HttpFetch for FailingFetch {
        fn fetch(&self, _url: String) -> BoxFuture<'_, Result<Vec<u8>, FetchError>> {
            Box::pin(async move { Err(FetchError::Request("boom".to_string())) })
        }
    }

    fn loader_over(fetch: Arc<dyn HttpFetch>, dir: &std::path::Path) -> ImageLoader {
        let cache = DiskCache::new(dir.to_path_buf(), 1024 * 1024, Arc::new(FixedClock)).unwrap();
        ImageLoader::new(fetch, cache, 4)
    }

    #[test]
    fn fetches_once_then_serves_from_disk() {
        let dir = tempfile::tempdir().unwrap();
        let fetch = Arc::new(CountingFetch {
            calls: AtomicUsize::new(0),
            bytes: b"art".to_vec(),
        });
        let loader = loader_over(fetch.clone(), dir.path());

        let path =
            pollster::block_on(loader.ensure_cached_inner("https://x/a.jpg".to_string())).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"art");
        assert_eq!(fetch.calls.load(Ordering::SeqCst), 1);

        // Second call for the same URL: served from disk, no second fetch.
        pollster::block_on(loader.ensure_cached_inner("https://x/a.jpg".to_string())).unwrap();
        assert_eq!(fetch.calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn concurrent_requests_for_the_same_url_share_one_fetch() {
        let dir = tempfile::tempdir().unwrap();
        let fetch = Arc::new(CountingFetch {
            calls: AtomicUsize::new(0),
            bytes: b"art".to_vec(),
        });
        let loader = Arc::new(loader_over(fetch.clone(), dir.path()));

        let a = loader.clone();
        let b = loader.clone();
        let (ra, rb) = pollster::block_on(async move {
            futures::join!(
                a.ensure_cached_inner("https://x/shared.jpg".to_string()),
                b.ensure_cached_inner("https://x/shared.jpg".to_string()),
            )
        });
        assert_eq!(ra.unwrap(), rb.unwrap());
        assert_eq!(fetch.calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_failed_fetch_is_not_cached_and_can_be_retried() {
        let dir = tempfile::tempdir().unwrap();
        let loader = loader_over(Arc::new(FailingFetch), dir.path());

        let result =
            pollster::block_on(loader.ensure_cached_inner("https://x/missing.jpg".to_string()));
        assert!(result.is_err());
        assert!(loader.cache.get("https://x/missing.jpg").is_none());
    }
}
