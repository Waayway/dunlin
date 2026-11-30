use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use app_core::{LoudnessCache, TrackId, TrackLoudness};
use serde::{Deserialize, Serialize};

use crate::error::LoudnessCacheError;

/// How many measurements the file keeps. At roughly 50 bytes each this is a file of about
/// a megabyte — more tracks than anyone plays through in a year, and a hard stop so a
/// cache under the user's home directory cannot grow without bound. Once full, new
/// measurements are dropped (and re-measured next time) rather than evicting a random
/// track: with no access times in the file there is no honest way to pick a victim.
const MAX_ENTRIES: usize = 20_000;

/// The file's own version. Nothing migrates it: a cache is disposable, so a document
/// this build does not recognise is replaced by an empty one, costing one re-measurement
/// per track and nothing else.
const VERSION: u32 = 1;

const FILE_NAME: &str = "loudness.json";

/// `<cache dir>/loudness.json` for this platform, per `directories::ProjectDirs` — the
/// same arrangement `app_images`' disk cache uses, and the *cache* directory rather than
/// the config one because every value in here is re-derivable by playing the track again.
pub fn cache_path(
    qualifier: &str,
    organization: &str,
    application: &str,
) -> Result<PathBuf, LoudnessCacheError> {
    let dirs = directories::ProjectDirs::from(qualifier, organization, application)
        .ok_or(LoudnessCacheError::NoCacheDir)?;
    Ok(dirs.cache_dir().join(FILE_NAME))
}

/// What the file holds: a version and one entry per track, keyed by track id.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Document {
    version: u32,
    #[serde(default)]
    tracks: BTreeMap<String, TrackLoudness>,
}

/// A `LoudnessCache` backed by one small JSON file, held in memory and rewritten
/// (write-then-rename) whenever a measurement arrives.
///
/// A measurement arrives at most once per track *end*, so "rewrite the whole file on
/// store" costs one small write every few minutes of listening — no debounce needed, and
/// no half-written file for the next run to trip over.
pub struct FileCache {
    path: PathBuf,
    entries: Mutex<BTreeMap<String, TrackLoudness>>,
}

impl FileCache {
    /// Opens (or creates) the cache for this platform's cache directory.
    pub fn open(
        qualifier: &str,
        organization: &str,
        application: &str,
    ) -> Result<Self, LoudnessCacheError> {
        Self::at(cache_path(qualifier, organization, application)?)
    }

    /// As [`FileCache::open`], but at an explicit path — what the tests use, and what a
    /// future `--cache-dir` flag would.
    pub fn at(path: PathBuf) -> Result<Self, LoudnessCacheError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|source| LoudnessCacheError::CreateDir {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let entries = read(&path);
        Ok(Self {
            path,
            entries: Mutex::new(entries),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn len(&self) -> usize {
        self.lock().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Same reasoning as `MemoryCache::lock`: nothing behind this mutex can be left
    /// inconsistent by a panic elsewhere.
    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, TrackLoudness>> {
        match self.entries.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

impl LoudnessCache for FileCache {
    fn get(&self, track: &TrackId) -> Option<TrackLoudness> {
        self.lock()
            .get(track.as_str())
            .copied()
            .filter(TrackLoudness::is_usable)
    }

    fn store(&self, track: &TrackId, loudness: TrackLoudness) {
        if !loudness.is_usable() || track.as_str().is_empty() {
            return;
        }
        let snapshot = {
            let mut entries = self.lock();
            let key = track.as_str().to_string();
            if entries.len() >= MAX_ENTRIES && !entries.contains_key(&key) {
                tracing::debug!(
                    entries = entries.len(),
                    "loudness cache full; this measurement is not kept"
                );
                return;
            }
            entries.insert(key, loudness);
            entries.clone()
        };
        if let Err(error) = write(&self.path, &snapshot) {
            // Not worth surfacing: the measurement is still in memory for this run, and
            // the worst case is measuring the track again next time.
            tracing::warn!(%error, "could not write the loudness cache");
        }
    }
}

/// Reads the file, or starts empty — for a missing file, an unreadable one, a corrupt
/// one, or one written by a version this build does not know. A cache has nothing worth
/// recovering by hand, which is exactly why this swallows what `app-settings` would back
/// up and report.
fn read(path: &Path) -> BTreeMap<String, TrackLoudness> {
    let Ok(bytes) = fs::read(path) else {
        return BTreeMap::new();
    };
    let Ok(document) = serde_json::from_slice::<Document>(&bytes) else {
        return BTreeMap::new();
    };
    if document.version != VERSION {
        return BTreeMap::new();
    }
    document
        .tracks
        .into_iter()
        .filter(|(id, loudness)| !id.is_empty() && loudness.is_usable())
        .take(MAX_ENTRIES)
        .collect()
}

/// Write-then-rename, so a reader never sees a partial file and a crash mid-write leaves
/// the previous cache intact.
fn write(path: &Path, tracks: &BTreeMap<String, TrackLoudness>) -> std::io::Result<()> {
    let document = Document {
        version: VERSION,
        tracks: tracks.clone(),
    };
    let bytes = serde_json::to_vec(&document).map_err(std::io::Error::other)?;
    let mut temp = path.as_os_str().to_os_string();
    temp.push(".tmp");
    let temp = PathBuf::from(temp);
    let written = (|| -> std::io::Result<()> {
        let mut file = fs::File::create(&temp)?;
        file.write_all(&bytes)?;
        file.sync_all()
    })();
    if let Err(source) = written {
        let _ = fs::remove_file(&temp);
        return Err(source);
    }
    fs::rename(&temp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cache(dir: &tempfile::TempDir) -> FileCache {
        FileCache::at(dir.path().join("sub").join(FILE_NAME)).expect("a writable temp dir")
    }

    #[test]
    fn a_measurement_survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let track = TrackId::new("track-sea-fog");
        {
            let first = cache(&dir);
            assert!(first.is_empty());
            first.store(&track, TrackLoudness::new(-9.03, 0.5));
            assert!(
                first.path().exists(),
                "the store should have written a file"
            );
        }
        let reopened = cache(&dir);
        assert_eq!(reopened.get(&track), Some(TrackLoudness::new(-9.03, 0.5)));
        assert_eq!(reopened.len(), 1);
    }

    #[test]
    fn the_file_is_plain_json_keyed_by_track_id() {
        let dir = tempfile::tempdir().unwrap();
        let cache = cache(&dir);
        cache.store(&TrackId::new("t1"), TrackLoudness::new(-9.0, 0.5));
        let text = fs::read_to_string(cache.path()).unwrap();
        assert!(text.contains("\"t1\""), "{text}");
        assert!(text.contains("\"integrated_lufs\":-9.0"), "{text}");
        assert!(text.contains("\"version\":1"), "{text}");
    }

    #[test]
    fn a_corrupt_or_future_file_starts_empty_instead_of_failing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        fs::write(&path, b"{ this is not json").unwrap();
        assert!(
            FileCache::at(path.clone())
                .expect("a corrupt cache is not an error")
                .is_empty()
        );

        fs::write(
            &path,
            br#"{"version": 99, "tracks": {"t1": {"integrated_lufs": -9.0, "peak": 0.5}}}"#,
        )
        .unwrap();
        assert!(
            FileCache::at(path.clone())
                .expect("a future cache is not an error")
                .is_empty(),
            "a version this build does not know is thrown away, not guessed at"
        );
    }

    #[test]
    fn an_unusable_entry_in_the_file_is_dropped_on_load() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        fs::write(
            &path,
            br#"{"version": 1, "tracks": {
                "t1": {"integrated_lufs": -9.0, "peak": 0.5},
                "t2": {"integrated_lufs": -999.0, "peak": 0.5},
                "": {"integrated_lufs": -9.0, "peak": 0.5}
            }}"#,
        )
        .unwrap();
        let cache = FileCache::at(path).unwrap();
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.get(&TrackId::new("t2")), None);
    }

    #[test]
    fn nothing_is_written_for_an_unusable_measurement() {
        let dir = tempfile::tempdir().unwrap();
        let cache = cache(&dir);
        cache.store(&TrackId::new("t1"), TrackLoudness::new(f32::INFINITY, 0.5));
        assert!(cache.is_empty());
        assert!(!cache.path().exists(), "no file for nothing to store");
    }
}
