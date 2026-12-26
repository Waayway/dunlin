use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::entry::CacheEntry;
use crate::index::Index;
use crate::key;

/// A cache hit: where the file is, and at what quality it was cached — the caller
/// decides whether that quality is still good enough (see `docs/audio-buffering.md`'s
/// "Local cache" section for the replacement rule); this crate only ever stores one
/// entry per track id, so a lower-quality hit found by [`AudioCache::lookup`] is not
/// used until [`AudioCache::promote`] replaces it with a better one.
#[derive(Debug, Clone, PartialEq)]
pub struct CacheHit {
    pub path: PathBuf,
    pub quality: String,
    pub size: u64,
}

/// A persistent, size-bounded, least-recently-used cache of complete track files, kept
/// in `dir` with an index of the same shape `app_settings`' own atomic-write pattern
/// uses (write a temp file, then rename over the target).
///
/// Every operation is best-effort: a directory that cannot be created, a file that
/// cannot be renamed, or a corrupt index are all logged and treated as "the cache has
/// nothing for this", never as a reason to fail the track that triggered them. `lookup`
/// and `promote` take no lock a caller needs to hold across a network call — the mutex
/// here only ever guards the in-memory index and is held for a few file-system calls at
/// most.
pub struct AudioCache {
    dir: PathBuf,
    max_bytes: AtomicU64,
    seq: AtomicU64,
    index: Mutex<Index>,
    /// Track ids that must never be evicted: the one currently playing, and the one
    /// queued up next. Replaced wholesale by `set_protected` whenever either changes.
    protected: Mutex<HashSet<String>>,
    hits: AtomicU64,
    misses: AtomicU64,
}

impl AudioCache {
    /// Opens (or creates on first use) a cache under `dir`. Loading the index verifies
    /// every entry against the directory, dropping anything a crash left missing or
    /// partial — see [`Index::load_verified`]. Never fails outright: a directory that
    /// does not exist yet, or cannot be read, is simply an empty cache.
    pub fn open(dir: impl Into<PathBuf>, max_bytes: u64) -> Self {
        let dir = dir.into();
        let index = Index::load_verified(&dir);
        Self {
            dir,
            max_bytes: AtomicU64::new(max_bytes),
            seq: AtomicU64::new(1),
            index: Mutex::new(index),
            protected: Mutex::new(HashSet::new()),
            hits: AtomicU64::new(0),
            misses: AtomicU64::new(0),
        }
    }

    pub fn max_bytes(&self) -> u64 {
        self.max_bytes.load(Ordering::Relaxed)
    }

    /// Changes the budget and evicts down to it immediately, so lowering the limit in
    /// the settings page frees the disk now rather than at the next promoted track.
    pub fn set_max_bytes(&self, max_bytes: u64) {
        self.max_bytes.store(max_bytes, Ordering::Relaxed);
        self.evict_over_budget();
    }

    pub fn usage_bytes(&self) -> u64 {
        self.lock_index().total_bytes()
    }

    pub fn entry_count(&self) -> usize {
        self.lock_index().len()
    }

    pub fn hits(&self) -> u64 {
        self.hits.load(Ordering::Relaxed)
    }

    pub fn misses(&self) -> u64 {
        self.misses.load(Ordering::Relaxed)
    }

    /// Replaces the set of track ids eviction must never touch: the one playing, and
    /// the one queued up next. An empty set (nothing playing) protects nothing.
    pub fn set_protected(&self, keys: impl IntoIterator<Item = String>) {
        *self.protected.lock().unwrap_or_else(|e| e.into_inner()) = keys.into_iter().collect();
    }

    /// Looks up `track_id` without touching its recency or the hit/miss counters — see
    /// [`Self::record_hit`]/[`Self::record_miss`], which the caller picks between once
    /// it has decided the cached quality is actually good enough to use.
    pub fn lookup(&self, track_id: &str) -> Option<CacheHit> {
        let index = self.lock_index();
        let entry = index.get(track_id)?;
        Some(CacheHit {
            path: self.dir.join(&entry.file_name),
            quality: entry.quality.clone(),
            size: entry.size,
        })
    }

    /// Drops `track_id`'s entry and deletes its file: the caller found it unreadable or
    /// corrupt and is about to fall through to the network. A no-op if there was no
    /// such entry.
    pub fn invalidate(&self, track_id: &str) {
        let mut index = self.lock_index();
        if let Some(entry) = index.remove(&self.dir, track_id) {
            let _ = fs::remove_file(self.dir.join(&entry.file_name));
        }
    }

    /// Call once a [`Self::lookup`] hit is actually going to be played: bumps recency
    /// (protecting it from the next eviction) and counts it in [`Self::hits`].
    pub fn record_hit(&self, track_id: &str) {
        self.hits.fetch_add(1, Ordering::Relaxed);
        let last_used = self.seq.fetch_add(1, Ordering::Relaxed);
        self.lock_index().touch(&self.dir, track_id, last_used);
    }

    /// Call whenever a lookup did not end up being used — absent, or present at too low
    /// a quality — so the Diagnostics line reflects every resolve the cache was asked
    /// about, not just the outright misses.
    pub fn record_miss(&self) {
        self.misses.fetch_add(1, Ordering::Relaxed);
    }

    /// Moves the already-complete file at `from_path` into the cache under a hashed name
    /// (never `track_id`'s title — see [`key::file_name`]), replacing any entry already
    /// held for this track, then evicts down to budget. `from_path` must be a finished,
    /// whole file — this crate never has a way to tell a partial one apart from a
    /// complete one, so that guarantee is entirely the caller's (see
    /// `playback::source_factory`'s promotion rule).
    pub fn promote(
        &self,
        track_id: &str,
        quality: &str,
        from_path: &Path,
        size: u64,
    ) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        crate::perms::set_dir_private(&self.dir);
        let file_name = key::file_name(track_id, quality);
        let dest = self.dir.join(&file_name);
        fs::rename(from_path, &dest)?;
        crate::perms::set_file_private(&dest);

        let last_used = self.seq.fetch_add(1, Ordering::Relaxed);
        let entry = CacheEntry {
            file_name,
            size,
            quality: quality.to_string(),
            last_used,
        };
        let mut index = self.lock_index();
        if let Some(old) = index.get(track_id).cloned()
            && old.file_name != entry.file_name
        {
            let _ = fs::remove_file(self.dir.join(&old.file_name));
        }
        index.insert(&self.dir, track_id.to_string(), entry);
        drop(index);
        self.evict_over_budget();
        Ok(())
    }

    /// Deletes every cached file and empties the index.
    pub fn clear(&self) -> io::Result<()> {
        let mut index = self.lock_index();
        for (_, entry) in index.oldest_first() {
            let _ = fs::remove_file(self.dir.join(&entry.file_name));
        }
        index.clear(&self.dir);
        Ok(())
    }

    fn evict_over_budget(&self) {
        let max_bytes = self.max_bytes();
        let protected = self.protected.lock().unwrap_or_else(|e| e.into_inner());
        let mut index = self.lock_index();
        let mut total = index.total_bytes();
        if total <= max_bytes {
            return;
        }
        for (track_id, entry) in index.oldest_first() {
            if total <= max_bytes {
                break;
            }
            if protected.contains(&track_id) {
                continue;
            }
            let path = self.dir.join(&entry.file_name);
            if let Err(error) = fs::remove_file(&path)
                && error.kind() != io::ErrorKind::NotFound
            {
                tracing::warn!(?path, %error, "could not remove an evicted cache file");
                continue;
            }
            index.remove(&self.dir, &track_id);
            total = total.saturating_sub(entry.size);
        }
    }

    fn lock_index(&self) -> std::sync::MutexGuard<'_, Index> {
        self.index.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "audio-cache-store-tests-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    /// A finished spool-like file sitting outside the cache dir, ready to be promoted.
    fn staged_file(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
        fs::create_dir_all(dir).unwrap();
        let path = dir.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn a_promoted_track_is_a_hit_afterwards() {
        let dir = fixture_dir("promote-then-hit");
        let staging = dir.join("staging");
        let cache = AudioCache::open(dir.join("cache"), 1_000_000);

        let file = staged_file(&staging, "t1.spool", b"0123456789");
        cache.promote("t1", "lossless", &file, 10).unwrap();

        let hit = cache.lookup("t1").expect("a promoted track is found");
        assert_eq!(hit.quality, "lossless");
        assert_eq!(hit.size, 10);
        assert!(hit.path.exists());
        assert!(!file.exists(), "the staged file was moved, not copied");

        cache.record_hit("t1");
        assert_eq!(cache.hits(), 1);
    }

    /// F-23: the cache directory and the file a promote lands must be owner-only, not
    /// whatever the umask happens to leave them at — the same bar
    /// `app_store::FileStore` already holds the session file to.
    #[cfg(unix)]
    #[test]
    fn promoting_leaves_the_cache_dir_and_the_file_owner_only() {
        use std::os::unix::fs::PermissionsExt;

        let dir = fixture_dir("promote-permissions");
        let staging = dir.join("staging");
        let cache_dir = dir.join("cache");
        let cache = AudioCache::open(cache_dir.clone(), 1_000_000);

        let file = staged_file(&staging, "t1.spool", b"0123456789");
        cache.promote("t1", "lossless", &file, 10).unwrap();

        let dir_mode = fs::metadata(&cache_dir).unwrap().permissions().mode();
        assert_eq!(dir_mode & 0o777, 0o700);
        let file_mode = fs::metadata(cache.lookup("t1").unwrap().path)
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(file_mode & 0o777, 0o600);
    }

    #[test]
    fn a_lookup_that_is_never_turned_into_a_hit_does_not_touch_the_counters() {
        let dir = fixture_dir("lookup-only");
        let cache = AudioCache::open(dir, 1_000_000);
        assert!(cache.lookup("absent").is_none());
        assert_eq!(cache.hits(), 0);
        assert_eq!(cache.misses(), 0);

        cache.record_miss();
        assert_eq!(cache.misses(), 1);
    }

    #[test]
    fn invalidate_drops_the_entry_and_deletes_its_file() {
        let dir = fixture_dir("invalidate");
        let staging = dir.join("staging");
        let cache = AudioCache::open(dir.join("cache"), 1_000_000);

        cache
            .promote(
                "t1",
                "lossless",
                &staged_file(&staging, "t1", b"0123456789"),
                10,
            )
            .unwrap();
        let path = cache.lookup("t1").unwrap().path;

        cache.invalidate("t1");

        assert!(cache.lookup("t1").is_none());
        assert!(!path.exists());
        // A no-op on a track id it has never heard of.
        cache.invalidate("never-cached");
    }

    #[test]
    fn eviction_removes_the_least_recently_used_track_first() {
        let dir = fixture_dir("lru");
        let staging = dir.join("staging");
        // Room for exactly two 10-byte entries.
        let cache = AudioCache::open(dir.join("cache"), 20);

        cache
            .promote(
                "t1",
                "lossless",
                &staged_file(&staging, "t1", b"0123456789"),
                10,
            )
            .unwrap();
        cache
            .promote(
                "t2",
                "lossless",
                &staged_file(&staging, "t2", b"0123456789"),
                10,
            )
            .unwrap();
        // Touch t1 so t2 becomes the least recently used.
        cache.record_hit("t1");
        cache
            .promote(
                "t3",
                "lossless",
                &staged_file(&staging, "t3", b"0123456789"),
                10,
            )
            .unwrap();

        assert!(cache.lookup("t1").is_some());
        assert!(
            cache.lookup("t2").is_none(),
            "t2 was the least recently used"
        );
        assert!(cache.lookup("t3").is_some());
        assert!(cache.usage_bytes() <= 20);
    }

    #[test]
    fn lowering_the_limit_evicts_immediately() {
        let dir = fixture_dir("lower-limit");
        let staging = dir.join("staging");
        let cache = AudioCache::open(dir.join("cache"), 1_000);

        cache
            .promote(
                "t1",
                "lossless",
                &staged_file(&staging, "t1", b"0123456789"),
                10,
            )
            .unwrap();
        cache
            .promote(
                "t2",
                "lossless",
                &staged_file(&staging, "t2", b"0123456789"),
                10,
            )
            .unwrap();
        assert_eq!(cache.usage_bytes(), 20);

        cache.set_max_bytes(10);
        assert_eq!(cache.usage_bytes(), 10);
        assert!(cache.lookup("t1").is_none());
        assert!(cache.lookup("t2").is_some());
    }

    #[test]
    fn a_protected_track_survives_eviction_even_as_the_oldest() {
        let dir = fixture_dir("protected");
        let staging = dir.join("staging");
        let cache = AudioCache::open(dir.join("cache"), 20);

        cache
            .promote(
                "playing",
                "lossless",
                &staged_file(&staging, "playing", b"0123456789"),
                10,
            )
            .unwrap();
        cache.set_protected(["playing".to_string()]);

        cache
            .promote(
                "t2",
                "lossless",
                &staged_file(&staging, "t2", b"0123456789"),
                10,
            )
            .unwrap();
        cache
            .promote(
                "t3",
                "lossless",
                &staged_file(&staging, "t3", b"0123456789"),
                10,
            )
            .unwrap();

        assert!(
            cache.lookup("playing").is_some(),
            "the currently-playing track must never be evicted"
        );
    }

    #[test]
    fn promoting_a_track_again_at_a_different_quality_replaces_the_old_file() {
        let dir = fixture_dir("replace");
        let staging = dir.join("staging");
        let cache = AudioCache::open(dir.join("cache"), 1_000_000);

        cache
            .promote("t1", "high", &staged_file(&staging, "t1-high", b"01234"), 5)
            .unwrap();
        let first_path = cache.lookup("t1").unwrap().path;

        cache
            .promote(
                "t1",
                "lossless",
                &staged_file(&staging, "t1-lossless", b"0123456789"),
                10,
            )
            .unwrap();

        let hit = cache.lookup("t1").unwrap();
        assert_eq!(hit.quality, "lossless");
        assert_eq!(hit.size, 10);
        assert!(
            !first_path.exists(),
            "the old lower-quality file is removed"
        );
        assert_eq!(cache.entry_count(), 1);
    }

    #[test]
    fn clear_removes_every_file_and_empties_the_index() {
        let dir = fixture_dir("clear");
        let staging = dir.join("staging");
        let cache = AudioCache::open(dir.join("cache"), 1_000_000);

        cache
            .promote(
                "t1",
                "lossless",
                &staged_file(&staging, "t1", b"0123456789"),
                10,
            )
            .unwrap();
        cache.clear().unwrap();

        assert_eq!(cache.entry_count(), 0);
        assert_eq!(cache.usage_bytes(), 0);
        assert!(cache.lookup("t1").is_none());
    }

    #[test]
    fn a_fresh_cache_directory_is_created_lazily_on_the_first_promotion() {
        let dir = fixture_dir("lazy-dir");
        let staging = dir.join("staging");
        let cache_dir = dir.join("cache");
        assert!(!cache_dir.exists());

        let cache = AudioCache::open(&cache_dir, 1_000_000);
        cache
            .promote("t1", "lossless", &staged_file(&staging, "t1", b"hello"), 5)
            .unwrap();
        assert!(cache_dir.is_dir());
    }
}
