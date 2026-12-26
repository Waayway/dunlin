use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::atomic_write::{atomic_write, backup_path};
use crate::error::SettingsError;
use crate::migrate::migrate;
use crate::queue_snapshot::QueueSnapshot;
use crate::settings::Settings;
use crate::store::SettingsStore;

/// `<config dir>/settings.json` for this platform, per `directories::ProjectDirs` —
/// the *config* dir, not the data dir `app-store` uses for the session (that one is
/// 0600 secrets) nor the cache dir `app-images` uses.
pub fn settings_path(
    qualifier: &str,
    organization: &str,
    application: &str,
) -> Result<PathBuf, SettingsError> {
    let dirs = ProjectDirs::from(qualifier, organization, application)
        .ok_or(SettingsError::NoConfigDir)?;
    Ok(dirs.config_dir().join("settings.json"))
}

/// Settings in one JSON file, written atomically.
pub struct FileStore {
    path: PathBuf,
    queue_path: PathBuf,
}

impl FileStore {
    /// Stores at an explicit path (tests; also a portable install).
    pub fn at(path: PathBuf) -> Self {
        let queue_path = path.with_file_name("queue.json");
        Self { path, queue_path }
    }

    /// Stores at [`settings_path`], creating the config directory if needed.
    pub fn in_config_dir(
        qualifier: &str,
        organization: &str,
        application: &str,
    ) -> Result<Self, SettingsError> {
        let path = settings_path(qualifier, organization, application)?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|source| SettingsError::Write {
                path: dir.to_path_buf(),
                source,
            })?;
        }
        Ok(Self::at(path))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn queue_path(&self) -> &Path {
        &self.queue_path
    }

    /// Moves an unreadable file aside to `<name>.bak` so it is recoverable by hand
    /// instead of being overwritten by the first save of the defaults.
    fn set_aside(&self, path: &Path, reason: &str) {
        let backup = backup_path(path);
        match fs::rename(path, &backup) {
            Ok(()) => tracing::warn!(
                path = %path.display(),
                backup = %backup.display(),
                reason,
                "unreadable settings file moved aside; starting from the defaults"
            ),
            Err(error) => tracing::warn!(
                path = %path.display(),
                error = %error,
                reason,
                "unreadable settings file could not be moved aside"
            ),
        }
    }
}

impl SettingsStore for FileStore {
    fn load(&self) -> Settings {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            // No file yet is the normal first run, not a problem to report.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Settings::default();
            }
            Err(error) => {
                tracing::warn!(
                    path = %self.path.display(),
                    error = %error,
                    "settings could not be read; using the defaults"
                );
                return Settings::default();
            }
        };
        match serde_json::from_str(&text).ok().and_then(migrate) {
            Some(settings) => settings,
            None => {
                self.set_aside(&self.path, "unparseable");
                Settings::default()
            }
        }
    }

    fn save(&self, settings: &Settings) -> Result<(), SettingsError> {
        let text = serde_json::to_string_pretty(&settings.clone().sanitized())?;
        atomic_write(&self.path, text.as_bytes())
    }

    fn load_queue(&self) -> Option<QueueSnapshot> {
        let text = fs::read_to_string(&self.queue_path).ok()?;
        match serde_json::from_str::<QueueSnapshot>(&text) {
            Ok(snapshot) if !snapshot.tracks.is_empty() => Some(snapshot),
            // A disposable document: an unreadable one is simply dropped (moved aside
            // for inspection), never allowed to stop the app from starting.
            Ok(_) => None,
            Err(_) => {
                self.set_aside(&self.queue_path, "unparseable queue");
                None
            }
        }
    }

    fn save_queue(&self, snapshot: &QueueSnapshot) -> Result<(), SettingsError> {
        let text = serde_json::to_string(snapshot)?;
        atomic_write(&self.queue_path, text.as_bytes())
    }

    fn clear_queue(&self) -> Result<(), SettingsError> {
        match fs::remove_file(&self.queue_path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(source) => Err(SettingsError::Write {
                path: self.queue_path.clone(),
                source,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use app_core::{PlayContext, QualityPreference, ReplayGainMode, TrackDuration};

    use super::*;
    use crate::atomic_write::temp_path;
    use crate::migrate::CURRENT_VERSION;
    use crate::queue_snapshot::SnapshotTrack;

    fn store(dir: &tempfile::TempDir) -> FileStore {
        FileStore::at(dir.path().join("settings.json"))
    }

    #[test]
    fn a_missing_file_loads_the_defaults_without_creating_anything() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        assert_eq!(store.load(), Settings::default());
        assert!(!store.path().exists());
    }

    #[test]
    fn saved_settings_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let settings = Settings {
            quality: QualityPreference::Lossless,
            replay_gain: ReplayGainMode::Album,
            replay_gain_pre_amp_db: 2.5,
            output_device: Some("Topping E30".to_string()),
            restore_queue: false,
            ..Settings::default()
        };
        store.save(&settings).unwrap();
        assert_eq!(store.load(), settings);
    }

    #[test]
    fn saving_writes_the_current_version_even_for_an_older_value() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        store
            .save(&Settings {
                version: 0,
                ..Settings::default()
            })
            .unwrap();
        let text = fs::read_to_string(store.path()).unwrap();
        assert!(
            text.contains(&format!("\"version\": {CURRENT_VERSION}")),
            "{text}"
        );
    }

    #[test]
    fn a_corrupt_file_falls_back_to_the_defaults_and_keeps_a_bak_copy() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        fs::write(store.path(), b"{not json at all").unwrap();

        assert_eq!(store.load(), Settings::default());
        let backup = backup_path(store.path());
        assert_eq!(fs::read(&backup).unwrap(), b"{not json at all");
        assert!(
            !store.path().exists(),
            "the corrupt file was moved, not copied"
        );

        // And the next save writes a clean file without disturbing the backup.
        store.save(&Settings::default()).unwrap();
        assert_eq!(store.load(), Settings::default());
        assert!(backup.exists());
    }

    #[test]
    fn a_json_document_of_the_wrong_shape_is_also_corrupt() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        fs::write(store.path(), b"[1, 2, 3]").unwrap();
        assert_eq!(store.load(), Settings::default());
        assert!(backup_path(store.path()).exists());
    }

    #[test]
    fn a_version_0_file_on_disk_is_migrated_on_load() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        fs::write(
            store.path(),
            br#"{"quality_preference": "Low", "cache_limit_mb": 100, "replay_gain": false}"#,
        )
        .unwrap();

        let settings = store.load();
        assert_eq!(settings.quality, QualityPreference::Low);
        assert_eq!(settings.image_cache_mb, 100);
        assert_eq!(settings.replay_gain, ReplayGainMode::Off);
        assert_eq!(settings.version, CURRENT_VERSION);
    }

    #[test]
    fn a_failed_save_leaves_the_previous_settings_readable() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let good = Settings {
            quality: QualityPreference::Lossless,
            ..Settings::default()
        };
        store.save(&good).unwrap();

        // Block the temp path with a directory: the write fails before the rename.
        fs::create_dir(temp_path(store.path())).unwrap();
        let error = store
            .save(&Settings {
                quality: QualityPreference::Low,
                ..Settings::default()
            })
            .expect_err("the temp write must fail");

        assert!(matches!(error, SettingsError::Write { .. }));
        assert_eq!(store.load(), good);
    }

    #[test]
    fn the_queue_snapshot_is_a_separate_document() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        assert!(store.load_queue().is_none());

        let snapshot = QueueSnapshot {
            version: 1,
            tracks: vec![SnapshotTrack {
                id: "t1".to_string(),
                title: "Title".to_string(),
                artist_id: "a1".to_string(),
                artist_name: "Artist".to_string(),
                album_id: "al1".to_string(),
                album_title: "Album".to_string(),
                track_number: 1,
                disc_number: 1,
                duration_secs: 100,
                explicit: false,
                ai: false,
                cover: None,
            }],
            index: 0,
            position_secs: 12,
            context: "album".to_string(),
            context_id: Some("al1".to_string()),
            context_title: Some("Album".to_string()),
            user_queue: Vec::new(),
            extra: serde_json::Map::new(),
        };
        store.save_queue(&snapshot).unwrap();
        assert_eq!(store.load_queue(), Some(snapshot));
        assert_eq!(
            store.load_queue().unwrap().play_context(),
            PlayContext::Album(app_core::AlbumId::new("al1"))
        );
        assert_eq!(
            store.load_queue().unwrap().position(),
            TrackDuration::from_secs(12)
        );

        store.clear_queue().unwrap();
        assert!(store.load_queue().is_none());
        // Clearing twice is not an error.
        store.clear_queue().unwrap();
    }

    #[test]
    fn a_corrupt_queue_file_costs_nothing_but_the_queue() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let settings = Settings {
            quality: QualityPreference::Low,
            ..Settings::default()
        };
        store.save(&settings).unwrap();
        fs::write(store.queue_path(), b"truncated{").unwrap();

        assert!(store.load_queue().is_none());
        assert_eq!(store.load(), settings, "the settings must be untouched");
        assert!(backup_path(store.queue_path()).exists());
    }
}
