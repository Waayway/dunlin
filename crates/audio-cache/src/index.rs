use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::entry::CacheEntry;

const INDEX_FILE: &str = "index.json";

#[derive(Default, Serialize, Deserialize)]
struct IndexFile {
    /// Keyed by track id — never a title, and never written to a file name (see
    /// [`crate::key::file_name`]), but this JSON file is already private app storage, not
    /// a directory listing, so the id itself is fine here.
    entries: BTreeMap<String, CacheEntry>,
}

/// The cache's index: which track ids map to which on-disk file, kept in memory and
/// mirrored to `index.json` on every change via write-then-rename.
pub(crate) struct Index {
    entries: BTreeMap<String, CacheEntry>,
}

impl Index {
    /// Loads `dir/index.json`, verifying every entry against the directory it describes:
    /// a missing file or one whose size no longer matches is dropped (and the stray file,
    /// if any, removed) rather than trusted — the index must never go on pointing at
    /// something a crash left missing or half-written. A directory that does not exist
    /// yet, or an index that fails to parse at all (truncated by a crash mid-write before
    /// this crate's own atomic rename existed, or simply absent on a fresh install), is
    /// treated the same as an empty cache rather than an error.
    pub(crate) fn load_verified(dir: &Path) -> Self {
        let raw = fs::read(dir.join(INDEX_FILE)).unwrap_or_default();
        let parsed: IndexFile = serde_json::from_slice(&raw).unwrap_or_default();

        let mut entries = BTreeMap::new();
        let mut dropped = false;
        for (track_id, entry) in parsed.entries {
            let path = dir.join(&entry.file_name);
            match fs::metadata(&path) {
                Ok(metadata) if metadata.is_file() && metadata.len() == entry.size => {
                    entries.insert(track_id, entry);
                }
                Ok(_) => {
                    tracing::warn!(
                        ?path,
                        "a cached file's size no longer matches the index; dropping it"
                    );
                    let _ = fs::remove_file(&path);
                    dropped = true;
                }
                Err(_) => {
                    tracing::warn!(
                        ?path,
                        "the index points at a cached file that is missing; dropping it"
                    );
                    dropped = true;
                }
            }
        }

        let index = Self { entries };
        if dropped {
            index.save(dir);
        }
        index
    }

    pub(crate) fn get(&self, track_id: &str) -> Option<&CacheEntry> {
        self.entries.get(track_id)
    }

    pub(crate) fn insert(&mut self, dir: &Path, track_id: String, entry: CacheEntry) {
        self.entries.insert(track_id, entry);
        self.save(dir);
    }

    pub(crate) fn remove(&mut self, dir: &Path, track_id: &str) -> Option<CacheEntry> {
        let removed = self.entries.remove(track_id);
        if removed.is_some() {
            self.save(dir);
        }
        removed
    }

    pub(crate) fn touch(&mut self, dir: &Path, track_id: &str, last_used: u64) {
        if let Some(entry) = self.entries.get_mut(track_id) {
            entry.last_used = last_used;
            self.save(dir);
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(crate) fn total_bytes(&self) -> u64 {
        self.entries.values().map(|entry| entry.size).sum()
    }

    /// Every `(track_id, entry)`, oldest-used first — the order eviction walks.
    pub(crate) fn oldest_first(&self) -> Vec<(String, CacheEntry)> {
        let mut all: Vec<_> = self
            .entries
            .iter()
            .map(|(id, entry)| (id.clone(), entry.clone()))
            .collect();
        all.sort_by_key(|(_, entry)| entry.last_used);
        all
    }

    pub(crate) fn clear(&mut self, dir: &Path) {
        self.entries.clear();
        self.save(dir);
    }

    fn save(&self, dir: &Path) {
        let Ok(bytes) = serde_json::to_vec(&IndexFile {
            entries: self.entries.clone(),
        }) else {
            return;
        };
        if let Err(error) = atomic_write(&dir.join(INDEX_FILE), &bytes) {
            tracing::warn!(%error, "could not save the audio cache index");
        }
    }
}

/// Write-then-rename, so a reader never sees a half-written index file and a failed
/// write leaves whatever index was already there untouched.
fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut temp: PathBuf = path.as_os_str().to_os_string().into();
    temp.as_mut_os_string().push(".tmp");
    fs::write(&temp, bytes)?;
    // `rename` preserves whatever mode `temp` already has, so the index file this
    // leaves `path` as ends up owner-only too.
    crate::perms::set_file_private(&temp);
    fs::rename(&temp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "audio-cache-index-tests-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn entry(file_name: &str, size: u64) -> CacheEntry {
        CacheEntry {
            file_name: file_name.to_string(),
            size,
            quality: "lossless".to_string(),
            last_used: 0,
        }
    }

    #[test]
    fn a_missing_index_is_an_empty_cache_not_an_error() {
        let dir = fixture_dir("missing");
        let index = Index::load_verified(&dir);
        assert_eq!(index.len(), 0);
    }

    #[test]
    fn a_truncated_index_file_is_an_empty_cache_not_a_crash() {
        let dir = fixture_dir("truncated");
        fs::write(dir.join(INDEX_FILE), b"{\"entries\": {\"t1\": {\"file_na").unwrap();
        let index = Index::load_verified(&dir);
        assert_eq!(index.len(), 0);
    }

    /// F-23: `index.json` holds track ids, which is why its own doc comment calls it
    /// "already private app storage" — it should be owner-only on disk, not whatever
    /// the umask leaves `fs::write` at.
    #[cfg(unix)]
    #[test]
    fn the_saved_index_file_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;

        let dir = fixture_dir("index-permissions");
        let mut index = Index {
            entries: BTreeMap::new(),
        };
        index.insert(&dir, "t1".to_string(), entry("abc.cache", 10));

        let mode = fs::metadata(dir.join(INDEX_FILE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn an_entry_whose_file_is_missing_is_dropped_on_load() {
        let dir = fixture_dir("missing-file");
        let mut index = Index {
            entries: BTreeMap::new(),
        };
        index.insert(&dir, "t1".to_string(), entry("abc.cache", 10));
        // The file was never actually written.
        let reloaded = Index::load_verified(&dir);
        assert_eq!(reloaded.len(), 0);
    }

    #[test]
    fn an_entry_whose_file_size_does_not_match_is_dropped_and_removed() {
        let dir = fixture_dir("partial-file");
        let mut index = Index {
            entries: BTreeMap::new(),
        };
        index.insert(&dir, "t1".to_string(), entry("abc.cache", 100));
        // A partial write: far smaller than the index claims.
        fs::write(dir.join("abc.cache"), b"short").unwrap();

        let reloaded = Index::load_verified(&dir);
        assert_eq!(reloaded.len(), 0);
        assert!(
            !dir.join("abc.cache").exists(),
            "the partial file is removed too"
        );
    }

    #[test]
    fn a_valid_entry_survives_a_reload() {
        let dir = fixture_dir("valid");
        let mut index = Index {
            entries: BTreeMap::new(),
        };
        index.insert(&dir, "t1".to_string(), entry("abc.cache", 5));
        fs::write(dir.join("abc.cache"), b"hello").unwrap();

        let reloaded = Index::load_verified(&dir);
        assert_eq!(reloaded.len(), 1);
        assert_eq!(reloaded.get("t1").unwrap().size, 5);
    }

    #[test]
    fn oldest_first_orders_by_last_used() {
        let dir = fixture_dir("order");
        let mut index = Index {
            entries: BTreeMap::new(),
        };
        let mut a = entry("a.cache", 1);
        a.last_used = 5;
        let mut b = entry("b.cache", 1);
        b.last_used = 1;
        index.insert(&dir, "a".to_string(), a);
        index.insert(&dir, "b".to_string(), b);

        let order = index.oldest_first();
        assert_eq!(order[0].0, "b");
        assert_eq!(order[1].0, "a");
    }
}
