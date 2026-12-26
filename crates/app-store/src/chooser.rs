use std::path::PathBuf;

use crate::{FileStore, KeyringBackend, KeyringStore, MemoryStore, SessionStore};

/// Picks the OS keyring if `backend` answers a `get()` round trip (which a real startup
/// needs to do anyway, to find out whether a session is already saved), otherwise falls
/// back to the 0600 file at `fallback_path`.
pub fn choose_store(
    backend: Box<dyn KeyringBackend>,
    fallback_path: PathBuf,
) -> Box<dyn SessionStore> {
    match backend.get() {
        Ok(_) => Box::new(KeyringStore::new(backend)),
        Err(_) => Box::new(FileStore::at(fallback_path)),
    }
}

/// As [`choose_store`], but for when there is no safe path to fall back to at all
/// (`ProjectDirs` could not resolve the app data directory) — refuses the /tmp session
/// fallback (F-23: a predictable, shared path on a multi-user box, readable by whoever
/// guesses the app name) in favour of an in-memory store, with one warning, rather than
/// silently writing the session somewhere every local user can read.
pub fn choose_store_or_memory(
    backend: Box<dyn KeyringBackend>,
    fallback_path: Option<PathBuf>,
) -> Box<dyn SessionStore> {
    if let Some(path) = fallback_path {
        return choose_store(backend, path);
    }
    match backend.get() {
        Ok(_) => Box::new(KeyringStore::new(backend)),
        Err(_) => {
            tracing::warn!(
                "no app data directory to fall back to and the OS keyring did not answer, so \
                 the session will not be saved between runs (kept in memory only) rather than \
                 written to a shared /tmp path"
            );
            Box::new(MemoryStore::new())
        }
    }
}

/// Production entry point on desktop: the OS keyring if this build has a real one and it
/// answers, otherwise the 0600 file in the app data dir.
///
/// Not available on Android: a plain file next to the app is not where a phone's tokens
/// belong (phase 8e hands in a Keystore-backed store instead), so the function is absent
/// rather than quietly writing one.
///
/// The `keyring_is_persistent` check in front of the backend is what stops a build
/// compiled without this OS's keyring feature from "succeeding" into the mock store and
/// losing the session at exit — on that build the 0600 file is strictly better, and the
/// warning says so once, at startup, where the owner will see it.
#[cfg(not(target_os = "android"))]
pub fn open_default_store(
    keyring_service: &str,
    keyring_account: &str,
    app_qualifier: &str,
    app_organization: &str,
    app_name: &str,
) -> std::io::Result<Box<dyn SessionStore>> {
    // `None` when `ProjectDirs` cannot resolve a home directory at all — refused (F-23)
    // rather than falling back to a predictable, shared `/tmp` path every local user can
    // read; see `choose_store_or_memory`.
    let fallback_path = directories::ProjectDirs::from(app_qualifier, app_organization, app_name)
        .map(|dirs| dirs.data_dir().join("session.json"));
    if let Some(path) = &fallback_path
        && let Some(parent) = path.parent()
    {
        std::fs::create_dir_all(parent)?;
    }

    if !crate::keyring_is_persistent() {
        return Ok(match fallback_path {
            Some(path) => {
                tracing::warn!(
                    "this build of `keyring` has no backend for this OS, so the session goes \
                     into {} instead; rebuild with the right keyring feature (see \
                     app-store/Cargo.toml)",
                    path.display()
                );
                Box::new(FileStore::at(path))
            }
            None => {
                tracing::warn!(
                    "this build of `keyring` has no backend for this OS, and no app data \
                     directory could be resolved either, so the session will not be saved \
                     between runs (kept in memory only)"
                );
                Box::new(MemoryStore::new())
            }
        });
    }

    let store = match crate::SecretServiceBackend::new(keyring_service, keyring_account) {
        Ok(backend) => {
            tracing::info!(
                backend = crate::keyring_backend_name(),
                "the session is stored in the OS keyring"
            );
            choose_store_or_memory(Box::new(backend), fallback_path)
        }
        Err(_) => match fallback_path {
            Some(path) => Box::new(FileStore::at(path)) as Box<dyn SessionStore>,
            None => {
                tracing::warn!(
                    "no keyring and no app data directory to fall back to, so the session will \
                     not be saved between runs (kept in memory only)"
                );
                Box::new(MemoryStore::new())
            }
        },
    };
    Ok(store)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StoreError;

    struct FailingBackend;
    impl KeyringBackend for FailingBackend {
        fn get(&self) -> Result<Option<Vec<u8>>, StoreError> {
            Err(StoreError::Keyring("no secret-service daemon".to_string()))
        }
        fn set(&self, _blob: &[u8]) -> Result<(), StoreError> {
            Err(StoreError::Keyring("no secret-service daemon".to_string()))
        }
        fn delete(&self) -> Result<(), StoreError> {
            Err(StoreError::Keyring("no secret-service daemon".to_string()))
        }
    }

    #[derive(Default)]
    struct WorkingBackend {
        blob: std::sync::Mutex<Option<Vec<u8>>>,
    }
    impl KeyringBackend for WorkingBackend {
        fn get(&self) -> Result<Option<Vec<u8>>, StoreError> {
            Ok(self.blob.lock().unwrap().clone())
        }
        fn set(&self, blob: &[u8]) -> Result<(), StoreError> {
            *self.blob.lock().unwrap() = Some(blob.to_vec());
            Ok(())
        }
        fn delete(&self) -> Result<(), StoreError> {
            *self.blob.lock().unwrap() = None;
            Ok(())
        }
    }

    #[test]
    fn falls_back_to_the_file_store_when_the_keyring_errors() {
        let dir = tempfile::tempdir().unwrap();
        let fallback_path = dir.path().join("session.json");

        let store = choose_store(Box::new(FailingBackend), fallback_path.clone());
        store.save(b"secret-blob").unwrap();

        // The chosen store wrote the fallback file directly (not through the backend).
        assert_eq!(std::fs::read(&fallback_path).unwrap(), b"secret-blob");
        assert_eq!(store.load().unwrap(), Some(b"secret-blob".to_vec()));
    }

    #[test]
    fn keeps_the_keyring_when_it_answers() {
        let dir = tempfile::tempdir().unwrap();
        let fallback_path = dir.path().join("session.json");

        let store = choose_store(Box::new(WorkingBackend::default()), fallback_path.clone());
        store.save(b"secret-blob").unwrap();

        // Went to the (fake) keyring, not the fallback file.
        assert!(!fallback_path.exists());
        assert_eq!(store.load().unwrap(), Some(b"secret-blob".to_vec()));
    }
}
