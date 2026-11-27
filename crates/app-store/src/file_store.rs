use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::{SessionStore, StoreError};

/// A `SessionStore` backed by one file, created with 0600 permissions (owner read/write
/// only) on Unix. Used when the OS keyring is not available.
pub struct FileStore {
    path: PathBuf,
}

impl FileStore {
    /// Stores the session at an explicit path (tests; also usable directly).
    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }

    /// Stores the session at `<app data dir>/session.json`, creating the directory if
    /// needed. `qualifier`/`organization`/`application` follow `directories::ProjectDirs`
    /// (e.g. `("com", "tidal-app", "tidal-app")`).
    pub fn in_app_data_dir(
        qualifier: &str,
        organization: &str,
        application: &str,
    ) -> Result<Self, StoreError> {
        let dirs = ProjectDirs::from(qualifier, organization, application)
            .ok_or(StoreError::NoAppDataDir)?;
        let dir = dirs.data_dir();
        fs::create_dir_all(dir)?;
        Ok(Self::at(dir.join("session.json")))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl SessionStore for FileStore {
    fn load(&self) -> Result<Option<Vec<u8>>, StoreError> {
        match fs::read(&self.path) {
            Ok(blob) => Ok(Some(blob)),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err.into()),
        }
    }

    fn save(&self, blob: &[u8]) -> Result<(), StoreError> {
        write_private(&self.path, blob)
    }

    fn clear(&self) -> Result<(), StoreError> {
        match fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err.into()),
        }
    }
}

#[cfg(unix)]
fn write_private(path: &Path, blob: &[u8]) -> Result<(), StoreError> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;

    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(blob)?;
    // `mode` only governs the initial `create`; force it again in case the file already
    // existed with looser permissions from a previous run.
    let mut permissions = file.metadata()?.permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut permissions, 0o600);
    fs::set_permissions(path, permissions)?;
    Ok(())
}

#[cfg(not(unix))]
fn write_private(path: &Path, blob: &[u8]) -> Result<(), StoreError> {
    fs::write(path, blob)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_a_blob() {
        let dir = tempfile::tempdir().unwrap();
        let store = FileStore::at(dir.path().join("session.json"));
        assert_eq!(store.load().unwrap(), None);

        store.save(b"secret-blob").unwrap();
        assert_eq!(store.load().unwrap(), Some(b"secret-blob".to_vec()));

        store.clear().unwrap();
        assert_eq!(store.load().unwrap(), None);
    }

    #[cfg(unix)]
    #[test]
    fn saved_file_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.json");
        let store = FileStore::at(path.clone());
        store.save(b"secret-blob").unwrap();

        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[cfg(unix)]
    #[test]
    fn overwriting_an_existing_looser_file_still_ends_up_0600() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.json");
        fs::write(&path, b"stale").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();

        let store = FileStore::at(path.clone());
        store.save(b"secret-blob").unwrap();

        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
