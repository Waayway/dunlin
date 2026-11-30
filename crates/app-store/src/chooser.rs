use std::path::PathBuf;

use crate::{FileStore, KeyringBackend, KeyringStore, SessionStore};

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

/// Production entry point on desktop: a real secret-service backend if the keyring
/// answers, otherwise the 0600 file in the app data dir.
///
/// Not available on Android: a plain file next to the app is not where a phone's tokens
/// belong (phase 8e hands in a Keystore-backed store instead), so the function is absent
/// rather than quietly writing one.
#[cfg(not(target_os = "android"))]
pub fn open_default_store(
    keyring_service: &str,
    keyring_account: &str,
    app_qualifier: &str,
    app_organization: &str,
    app_name: &str,
) -> std::io::Result<Box<dyn SessionStore>> {
    let fallback_path = directories::ProjectDirs::from(app_qualifier, app_organization, app_name)
        .map(|dirs| dirs.data_dir().join("session.json"))
        .unwrap_or_else(|| std::env::temp_dir().join(format!("{app_name}-session.json")));
    if let Some(parent) = fallback_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let store = match crate::SecretServiceBackend::new(keyring_service, keyring_account) {
        Ok(backend) => choose_store(Box::new(backend), fallback_path),
        Err(_) => Box::new(FileStore::at(fallback_path)),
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
