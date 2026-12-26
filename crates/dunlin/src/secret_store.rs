//! The app's `integrations::SecretStore`, on the same keyring the login session uses.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use app_store::SessionStore;
use integrations::{SecretError, SecretStore};

/// Opens the store for one key. Injected so the tests can run without a keyring daemon;
/// production passes the one built by `in_app_data_dir` below.
type OpenStore = Box<dyn Fn(&str) -> Box<dyn SessionStore> + Send + Sync>;

/// The ListenBrainz token and the Last.fm session key, in the OS keyring — one keyring
/// entry per `integrations::keys` name, under the same service as the login session, with
/// the same 0600-file fallback when there is no secret-service daemon.
///
/// It reuses `app_store::choose_store` rather than opening a keyring of its own: that
/// function is what decides "keyring if it answers, else the private file", and having
/// two different answers to that question in one app is how a token ends up written
/// somewhere the user did not expect. What differs per secret is only the keyring
/// *account* (the key name) and the fallback file name, so all of this app's secrets stay
/// under one service and are removed together when the user clears the keyring entry.
pub struct OsKeyringSecretStore {
    open: OpenStore,
    /// One chosen store per key. Cached because `choose_store` probes the keyring with a
    /// `get()` round trip, and a settings page that redraws must not re-probe the keyring
    /// on every frame.
    stores: Mutex<HashMap<String, Arc<dyn SessionStore>>>,
}

impl OsKeyringSecretStore {
    pub fn new(open: OpenStore) -> Self {
        Self {
            open,
            stores: Mutex::new(HashMap::new()),
        }
    }

    /// Production: keyring entries under `service`, falling back to
    /// `<app data dir>/<key>.secret` (0600) when the keyring cannot be reached.
    pub fn in_app_data_dir(
        service: &str,
        qualifier: &str,
        organization: &str,
        application: &str,
    ) -> std::io::Result<Self> {
        // `None` when `ProjectDirs` cannot resolve a home directory at all — refused
        // (F-23) rather than falling back to a predictable, shared `/tmp` path every
        // local user can read.
        let dir = directories::ProjectDirs::from(qualifier, organization, application)
            .map(|dirs| dirs.data_dir().to_path_buf());
        if let Some(dir) = &dir {
            std::fs::create_dir_all(dir)?;
        } else {
            tracing::warn!(
                "no app data directory could be resolved, so a secret with no OS keyring \
                 entry (ListenBrainz, Last.fm) will not be saved between runs (kept in \
                 memory only) rather than written to a shared /tmp path"
            );
        }
        let service = service.to_string();
        Ok(Self::new(Box::new(move |key| {
            let fallback = dir.as_deref().map(|dir| fallback_path(dir, key));
            match app_store::SecretServiceBackend::new(&service, key) {
                Ok(backend) => app_store::choose_store_or_memory(Box::new(backend), fallback),
                Err(_) => match fallback {
                    Some(fallback) => Box::new(app_store::FileStore::at(fallback)),
                    None => Box::new(app_store::MemoryStore::new()),
                },
            }
        })))
    }

    fn store(&self, key: &str) -> Arc<dyn SessionStore> {
        let mut stores = match self.stores.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        if let Some(store) = stores.get(key) {
            return Arc::clone(store);
        }
        let store: Arc<dyn SessionStore> = Arc::from((self.open)(key));
        stores.insert(key.to_string(), Arc::clone(&store));
        store
    }
}

impl SecretStore for OsKeyringSecretStore {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        let blob = self
            .store(key)
            .load()
            .map_err(|err| SecretError::Backend(err.to_string()))?;
        match blob {
            // A secret that is not valid UTF-8 was not written by this app: report it as
            // a backend failure rather than guessing at the bytes (and never echo them).
            Some(bytes) => String::from_utf8(bytes)
                .map(Some)
                .map_err(|_| SecretError::Backend(format!("{key} is not valid UTF-8"))),
            None => Ok(None),
        }
    }

    fn set(&self, key: &str, value: &str) -> Result<(), SecretError> {
        self.store(key)
            .save(value.as_bytes())
            .map_err(|err| SecretError::Backend(err.to_string()))
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        self.store(key)
            .clear()
            .map_err(|err| SecretError::Backend(err.to_string()))
    }
}

/// `listenbrainz.user-token` becomes `<data dir>/listenbrainz.user-token.secret`. The key
/// names are fixed constants in `integrations::keys`, so no path separator can appear in
/// one, but a stray separator would escape the directory — so it is replaced.
fn fallback_path(dir: &std::path::Path, key: &str) -> PathBuf {
    let name: String = key
        .chars()
        .map(|character| match character {
            '/' | '\\' => '-',
            other => other,
        })
        .collect();
    dir.join(format!("{name}.secret"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use integrations::keys;

    /// Every key gets its own file, as it gets its own keyring entry in production.
    fn file_backed(dir: &std::path::Path) -> OsKeyringSecretStore {
        let dir = dir.to_path_buf();
        OsKeyringSecretStore::new(Box::new(move |key| {
            Box::new(app_store::FileStore::at(fallback_path(&dir, key)))
        }))
    }

    #[test]
    fn a_token_round_trips_and_can_be_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let store = file_backed(dir.path());
        assert_eq!(store.get(keys::LISTENBRAINZ_TOKEN).unwrap(), None);

        store.set(keys::LISTENBRAINZ_TOKEN, "a-token").unwrap();
        assert_eq!(
            store.get(keys::LISTENBRAINZ_TOKEN).unwrap().as_deref(),
            Some("a-token")
        );

        store.delete(keys::LISTENBRAINZ_TOKEN).unwrap();
        assert_eq!(store.get(keys::LISTENBRAINZ_TOKEN).unwrap(), None);
    }

    #[test]
    fn each_key_is_stored_on_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let store = file_backed(dir.path());
        store.set(keys::LASTFM_SESSION_KEY, "session").unwrap();
        store.set(keys::LASTFM_USERNAME, "someone").unwrap();

        assert_eq!(
            store.get(keys::LASTFM_SESSION_KEY).unwrap().as_deref(),
            Some("session")
        );
        store.delete(keys::LASTFM_SESSION_KEY).unwrap();
        // Deleting the key does not take the user name with it; the caller clears both.
        assert_eq!(
            store.get(keys::LASTFM_USERNAME).unwrap().as_deref(),
            Some("someone")
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_fallback_file_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let store = file_backed(dir.path());
        store.set(keys::LISTENBRAINZ_TOKEN, "a-token").unwrap();

        let path = fallback_path(dir.path(), keys::LISTENBRAINZ_TOKEN);
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn a_key_name_cannot_escape_the_data_directory() {
        let path = fallback_path(std::path::Path::new("/data"), "../../etc/passwd");
        assert_eq!(path, PathBuf::from("/data/..-..-etc-passwd.secret"));
    }

    #[test]
    fn a_non_utf8_secret_is_an_error_rather_than_a_panic() {
        let dir = tempfile::tempdir().unwrap();
        let store = file_backed(dir.path());
        std::fs::write(
            fallback_path(dir.path(), keys::LISTENBRAINZ_TOKEN),
            [0xff, 0xfe],
        )
        .unwrap();

        let error = store.get(keys::LISTENBRAINZ_TOKEN).unwrap_err();
        assert!(matches!(error, SecretError::Backend(_)));
        // The message names the key, never the bytes.
        assert!(error.to_string().contains(keys::LISTENBRAINZ_TOKEN));
    }

    #[test]
    fn the_store_for_a_key_is_opened_once() {
        let dir = tempfile::tempdir().unwrap();
        let opened = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = Arc::clone(&opened);
        let path = dir.path().to_path_buf();
        let store = OsKeyringSecretStore::new(Box::new(move |key| {
            counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Box::new(app_store::FileStore::at(fallback_path(&path, key)))
        }));

        for _ in 0..5 {
            let _ = store.get(keys::LISTENBRAINZ_TOKEN);
        }
        assert_eq!(opened.load(std::sync::atomic::Ordering::Relaxed), 1);
    }
}
