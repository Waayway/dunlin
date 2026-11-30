use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::clock::Clock;

/// `DefaultHasher::new()` always starts from the same fixed keys (unlike `HashMap`'s
/// `RandomState`, which seeds per-process), so this is stable across runs — a change
/// across a future Rust toolchain would only cost a cache miss, not a correctness bug.
fn cache_key(url: &str) -> String {
    let mut hasher = DefaultHasher::new();
    url.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// An on-disk, size-bounded, least-recently-used image cache. Recency is the file's
/// mtime, stamped from an injected `Clock` on every read and write so eviction is
/// deterministic to test.
pub struct DiskCache {
    dir: PathBuf,
    /// Settable while running (the Storage section of the settings page), so it is an
    /// atomic rather than a plain field: the loader is behind an `Arc` and shared with
    /// every in-flight fetch.
    max_bytes: AtomicU64,
    clock: Arc<dyn Clock>,
}

impl DiskCache {
    pub fn new(dir: PathBuf, max_bytes: u64, clock: Arc<dyn Clock>) -> std::io::Result<Self> {
        fs::create_dir_all(&dir)?;
        Ok(Self {
            dir,
            max_bytes: AtomicU64::new(max_bytes),
            clock,
        })
    }

    fn path_for(&self, url: &str) -> PathBuf {
        self.dir.join(cache_key(url))
    }

    pub fn max_bytes(&self) -> u64 {
        self.max_bytes.load(Ordering::Relaxed)
    }

    /// Changes the budget and evicts down to it straight away, so lowering the limit in
    /// the settings page frees the disk now rather than at the next cached image.
    pub fn set_max_bytes(&self, max_bytes: u64) -> std::io::Result<()> {
        self.max_bytes.store(max_bytes, Ordering::Relaxed);
        self.evict_over_budget()
    }

    /// How much the cache currently occupies, in bytes. Walks the directory rather than
    /// keeping a counter: the number is only ever shown to a human, and a counter would
    /// drift the first time anything else touched the directory.
    pub fn usage_bytes(&self) -> u64 {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return 0;
        };
        entries
            .flatten()
            .filter_map(|entry| entry.metadata().ok())
            .filter(|metadata| metadata.is_file())
            .map(|metadata| metadata.len())
            .sum()
    }

    /// Deletes every cached file, leaving the directory in place.
    pub fn clear(&self) -> std::io::Result<()> {
        for entry in fs::read_dir(&self.dir)? {
            let entry = entry?;
            if entry.metadata()?.is_file() {
                fs::remove_file(entry.path())?;
            }
        }
        Ok(())
    }

    /// Returns the cached file's path if present, touching its recency. Does not fetch.
    ///
    /// A zero-length entry counts as absent and is deleted on sight. `put` cannot create
    /// one any more, but an entry written by an older build still can be there, and
    /// handing it to gpui's `img()` is what produced
    /// `Failed to load asset: Usvg(ParsingFailed(NoRootNode))` on every start: gpui tries
    /// `image::guess_format` first and, when that fails, re-reads the bytes as an SVG.
    pub fn get(&self, url: &str) -> Option<PathBuf> {
        let path = self.path_for(url);
        if !fs::metadata(&path).is_ok_and(|meta| meta.len() > 0) {
            let _ = fs::remove_file(&path);
            return None;
        }
        self.touch(&path);
        Some(path)
    }

    /// Writes `bytes` for `url`, then evicts the least-recently-used files until the
    /// cache is back under `max_bytes`.
    ///
    /// Refuses an empty body. A 200 with no content is not an image — a truncated CDN
    /// response, a proxy that answered a HEAD, the `emptyimage` fixture in `app-fakes` —
    /// and caching it means every later render of that cover decodes nothing, fails, and
    /// logs. Rejecting it here turns a permanent per-render error into one failed fetch,
    /// after which `Cover` keeps its gradient placeholder.
    pub fn put(&self, url: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
        if bytes.is_empty() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "the response body was empty, so there is no image to cache",
            ));
        }
        let path = self.path_for(url);
        fs::write(&path, bytes)?;
        self.touch(&path);
        self.evict_over_budget()?;
        Ok(path)
    }

    fn touch(&self, path: &Path) {
        if let Ok(file) = fs::File::open(path) {
            let _ = file.set_modified(self.clock.now());
        }
    }

    fn evict_over_budget(&self) -> std::io::Result<()> {
        let mut entries: Vec<(PathBuf, u64, std::time::SystemTime)> = Vec::new();
        let mut total: u64 = 0;
        for entry in fs::read_dir(&self.dir)? {
            let entry = entry?;
            let metadata = entry.metadata()?;
            if !metadata.is_file() {
                continue;
            }
            total += metadata.len();
            entries.push((entry.path(), metadata.len(), metadata.modified()?));
        }
        let max_bytes = self.max_bytes();
        if total <= max_bytes {
            return Ok(());
        }
        entries.sort_by_key(|(_, _, modified)| *modified);
        for (path, size, _) in entries {
            if total <= max_bytes {
                break;
            }
            if fs::remove_file(&path).is_ok() {
                total = total.saturating_sub(size);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::{Duration, SystemTime};

    use super::*;

    struct FakeClock(Mutex<SystemTime>);

    impl FakeClock {
        fn new() -> Arc<Self> {
            Arc::new(Self(Mutex::new(SystemTime::UNIX_EPOCH)))
        }

        fn advance(&self, by: Duration) {
            let mut guard = self.0.lock().unwrap();
            *guard += by;
        }
    }

    impl Clock for FakeClock {
        fn now(&self) -> SystemTime {
            *self.0.lock().unwrap()
        }
    }

    #[test]
    fn put_then_get_round_trips_the_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let cache = DiskCache::new(dir.path().to_path_buf(), 1024, FakeClock::new()).unwrap();

        let path = cache.put("https://example.com/a.jpg", b"hello").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"hello");
        assert_eq!(cache.get("https://example.com/a.jpg"), Some(path));
    }

    #[test]
    fn same_url_always_maps_to_the_same_key() {
        assert_eq!(
            cache_key("https://resources.tidal.com/images/a/320x320.jpg"),
            cache_key("https://resources.tidal.com/images/a/320x320.jpg")
        );
        assert_ne!(
            cache_key("https://resources.tidal.com/images/a/320x320.jpg"),
            cache_key("https://resources.tidal.com/images/b/320x320.jpg")
        );
    }

    #[test]
    fn missing_url_is_none() {
        let dir = tempfile::tempdir().unwrap();
        let cache = DiskCache::new(dir.path().to_path_buf(), 1024, FakeClock::new()).unwrap();
        assert_eq!(cache.get("https://example.com/missing.jpg"), None);
    }

    /// The `NoRootNode` warning's root cause: an empty body got cached and was then handed
    /// to gpui's `img()` on every render, which retried it as an SVG and logged.
    #[test]
    fn an_empty_body_is_refused_rather_than_cached() {
        let dir = tempfile::tempdir().unwrap();
        let cache = DiskCache::new(dir.path().to_path_buf(), 1024, FakeClock::new()).unwrap();

        let error = cache
            .put("https://example.com/empty.jpg", b"")
            .expect_err("an empty body is not an image");
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
        assert_eq!(cache.get("https://example.com/empty.jpg"), None);
        assert_eq!(cache.usage_bytes(), 0, "nothing was written");
    }

    /// …and an empty entry an older build already wrote is a miss, not a hit, so it is
    /// never handed out even once.
    #[test]
    fn an_empty_entry_left_by_an_older_build_reads_as_a_miss_and_is_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let cache = DiskCache::new(dir.path().to_path_buf(), 1024, FakeClock::new()).unwrap();
        let url = "https://example.com/stale.jpg";
        let stale = cache.path_for(url);
        fs::write(&stale, b"").unwrap();

        assert_eq!(cache.get(url), None);
        assert!(!stale.exists(), "the useless entry is cleaned up");
    }

    #[test]
    fn evicts_the_least_recently_used_entry_once_over_budget() {
        let dir = tempfile::tempdir().unwrap();
        let clock = FakeClock::new();
        // Each entry is 10 bytes; a 25-byte budget allows two but not three.
        let cache = DiskCache::new(dir.path().to_path_buf(), 25, clock.clone()).unwrap();

        cache
            .put("https://example.com/a.jpg", b"0123456789")
            .unwrap();
        clock.advance(Duration::from_secs(1));
        cache
            .put("https://example.com/b.jpg", b"0123456789")
            .unwrap();
        clock.advance(Duration::from_secs(1));
        // Over budget (30 bytes for a 25-byte cap): evicts "a", the least recently used.
        cache
            .put("https://example.com/c.jpg", b"0123456789")
            .unwrap();

        assert_eq!(cache.get("https://example.com/a.jpg"), None);
        assert!(cache.get("https://example.com/b.jpg").is_some());
        assert!(cache.get("https://example.com/c.jpg").is_some());
    }

    #[test]
    fn usage_counts_every_cached_file_and_clear_empties_it() {
        let dir = tempfile::tempdir().unwrap();
        let cache = DiskCache::new(dir.path().to_path_buf(), 1024, FakeClock::new()).unwrap();
        assert_eq!(cache.usage_bytes(), 0);

        cache
            .put("https://example.com/a.jpg", b"0123456789")
            .unwrap();
        cache.put("https://example.com/b.jpg", b"01234").unwrap();
        assert_eq!(cache.usage_bytes(), 15);

        cache.clear().unwrap();
        assert_eq!(cache.usage_bytes(), 0);
        assert_eq!(cache.get("https://example.com/a.jpg"), None);
        // The directory is still there, so the next put does not have to recreate it.
        cache.put("https://example.com/c.jpg", b"x").unwrap();
        assert_eq!(cache.usage_bytes(), 1);
    }

    #[test]
    fn lowering_the_budget_evicts_straight_away() {
        let dir = tempfile::tempdir().unwrap();
        let clock = FakeClock::new();
        let cache = DiskCache::new(dir.path().to_path_buf(), 1024, clock.clone()).unwrap();
        cache
            .put("https://example.com/a.jpg", b"0123456789")
            .unwrap();
        clock.advance(Duration::from_secs(1));
        cache
            .put("https://example.com/b.jpg", b"0123456789")
            .unwrap();
        assert_eq!(cache.usage_bytes(), 20);

        // Room for one entry only: the least recently used goes.
        cache.set_max_bytes(15).unwrap();
        assert_eq!(cache.max_bytes(), 15);
        assert_eq!(cache.usage_bytes(), 10);
        assert_eq!(cache.get("https://example.com/a.jpg"), None);
        assert!(cache.get("https://example.com/b.jpg").is_some());
    }

    #[test]
    fn raising_the_budget_evicts_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let cache = DiskCache::new(dir.path().to_path_buf(), 25, FakeClock::new()).unwrap();
        cache
            .put("https://example.com/a.jpg", b"0123456789")
            .unwrap();
        cache.set_max_bytes(1_000_000).unwrap();
        assert_eq!(cache.usage_bytes(), 10);
    }

    #[test]
    fn reading_an_entry_protects_it_from_the_next_eviction() {
        let dir = tempfile::tempdir().unwrap();
        let clock = FakeClock::new();
        let cache = DiskCache::new(dir.path().to_path_buf(), 25, clock.clone()).unwrap();

        cache
            .put("https://example.com/a.jpg", b"0123456789")
            .unwrap();
        clock.advance(Duration::from_secs(1));
        cache
            .put("https://example.com/b.jpg", b"0123456789")
            .unwrap();
        clock.advance(Duration::from_secs(1));
        // Touch "a" so it is now more recent than "b".
        assert!(cache.get("https://example.com/a.jpg").is_some());
        clock.advance(Duration::from_secs(1));

        cache
            .put("https://example.com/c.jpg", b"0123456789")
            .unwrap();

        assert!(cache.get("https://example.com/a.jpg").is_some());
        assert_eq!(cache.get("https://example.com/b.jpg"), None);
        assert!(cache.get("https://example.com/c.jpg").is_some());
    }
}
