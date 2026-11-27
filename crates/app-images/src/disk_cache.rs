use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;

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
    max_bytes: u64,
    clock: Arc<dyn Clock>,
}

impl DiskCache {
    pub fn new(dir: PathBuf, max_bytes: u64, clock: Arc<dyn Clock>) -> std::io::Result<Self> {
        fs::create_dir_all(&dir)?;
        Ok(Self {
            dir,
            max_bytes,
            clock,
        })
    }

    fn path_for(&self, url: &str) -> PathBuf {
        self.dir.join(cache_key(url))
    }

    /// Returns the cached file's path if present, touching its recency. Does not fetch.
    pub fn get(&self, url: &str) -> Option<PathBuf> {
        let path = self.path_for(url);
        if !path.exists() {
            return None;
        }
        self.touch(&path);
        Some(path)
    }

    /// Writes `bytes` for `url`, then evicts the least-recently-used files until the
    /// cache is back under `max_bytes`.
    pub fn put(&self, url: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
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
        if total <= self.max_bytes {
            return Ok(());
        }
        entries.sort_by_key(|(_, _, modified)| *modified);
        for (path, size, _) in entries {
            if total <= self.max_bytes {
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
