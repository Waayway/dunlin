use std::sync::Arc;

use app_core::SecretStore;

use crate::{SessionStore, StoreError};

/// The TIDAL session blob kept in an [`app_core::SecretStore`] instead of in a keyring or
/// a file of our own.
///
/// This is the Android (and, later, iOS) answer to "where does the refresh token live".
/// `keyring` is `cfg(not(target_os = "android"))` here by design, and the platform's own
/// secure storage is reachable only from the platform side — on Android an
/// `AndroidKeyStore`-wrapped AES key over a file in `filesDir`, handed to Rust as a
/// `SecretStore` through `dunlin_ffi::SecretStoreCallback`. So the session takes the same
/// road the scrobbler tokens already take, and nothing in `tidal-api` changes.
///
/// **Hex, not UTF-8.** `SessionStore` is declared as opaque bytes and a `SecretStore` is
/// declared as strings. The blob happens to be JSON today, but encoding it as hex rather
/// than assuming that keeps the two contracts honest and costs a few kilobytes on a value
/// that is written once per login. It also means a malformed stored value cannot come
/// back as half a blob: [`SecretSessionStore::load`] treats anything it cannot decode as
/// "nothing stored", which is the same answer a fresh install gives and the only one a
/// user can clear by signing in again.
pub struct SecretSessionStore {
    secrets: Arc<dyn SecretStore>,
    key: String,
}

impl SecretSessionStore {
    /// `key` is the secret-store key the blob is kept under — the same string the
    /// platform side uses to name the entry, so it is the caller's to choose (and to keep
    /// stable across releases, or every user is signed out).
    pub fn new(secrets: Arc<dyn SecretStore>, key: impl Into<String>) -> Self {
        Self {
            secrets,
            key: key.into(),
        }
    }
}

impl SessionStore for SecretSessionStore {
    fn load(&self) -> Result<Option<Vec<u8>>, StoreError> {
        let stored = self
            .secrets
            .get(&self.key)
            .map_err(|error| StoreError::Secret(error.to_string()))?;
        Ok(stored.as_deref().and_then(from_hex))
    }

    fn save(&self, blob: &[u8]) -> Result<(), StoreError> {
        self.secrets
            .set(&self.key, &to_hex(blob))
            .map_err(|error| StoreError::Secret(error.to_string()))
    }

    fn clear(&self) -> Result<(), StoreError> {
        self.secrets
            .delete(&self.key)
            .map_err(|error| StoreError::Secret(error.to_string()))
    }
}

fn to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// `None` for anything that is not an even-length run of hex digits. A stored value that
/// cannot be decoded is treated as absent rather than as an error: see the type's docs.
fn from_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let bytes = text.as_bytes();
    (0..bytes.len() / 2)
        .map(|index| {
            let pair = std::str::from_utf8(&bytes[index * 2..index * 2 + 2]).ok()?;
            u8::from_str_radix(pair, 16).ok()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// A secret store that can also be told to fail, standing in for a Keystore that is
    /// unavailable.
    #[derive(Default)]
    struct FakeSecrets {
        values: Mutex<Vec<(String, String)>>,
        fail: bool,
    }

    impl FakeSecrets {
        fn stored(&self) -> Vec<(String, String)> {
            self.values.lock().expect("the test lock").clone()
        }
    }

    impl SecretStore for FakeSecrets {
        fn get(&self, key: &str) -> Result<Option<String>, app_core::SecretError> {
            if self.fail {
                return Err(app_core::SecretError::Unavailable);
            }
            Ok(self
                .values
                .lock()
                .expect("the test lock")
                .iter()
                .find(|(stored, _)| stored == key)
                .map(|(_, value)| value.clone()))
        }

        fn set(&self, key: &str, value: &str) -> Result<(), app_core::SecretError> {
            if self.fail {
                return Err(app_core::SecretError::Unavailable);
            }
            let mut values = self.values.lock().expect("the test lock");
            values.retain(|(stored, _)| stored != key);
            values.push((key.to_string(), value.to_string()));
            Ok(())
        }

        fn delete(&self, key: &str) -> Result<(), app_core::SecretError> {
            let mut values = self.values.lock().expect("the test lock");
            values.retain(|(stored, _)| stored != key);
            Ok(())
        }
    }

    fn store(secrets: Arc<FakeSecrets>) -> SecretSessionStore {
        SecretSessionStore::new(secrets, "tidal-session")
    }

    #[test]
    fn a_blob_survives_a_round_trip_unchanged() {
        let secrets = Arc::new(FakeSecrets::default());
        let session = store(Arc::clone(&secrets));
        // Deliberately not valid UTF-8: the contract is bytes.
        let blob = vec![0x00, 0x7f, 0x80, 0xff, b'{', b'}'];
        session.save(&blob).expect("it saves");
        assert_eq!(session.load().expect("it loads"), Some(blob));
    }

    #[test]
    fn nothing_stored_is_not_an_error() {
        let session = store(Arc::new(FakeSecrets::default()));
        assert_eq!(session.load().expect("it loads"), None);
    }

    #[test]
    fn a_corrupt_stored_value_reads_as_nothing_stored() {
        let secrets = Arc::new(FakeSecrets::default());
        secrets
            .set("tidal-session", "not hex at all")
            .expect("it sets");
        assert_eq!(
            store(Arc::clone(&secrets)).load().expect("it loads"),
            None,
            "a value that cannot be decoded must look like a fresh install"
        );
    }

    #[test]
    fn clearing_removes_the_entry() {
        let secrets = Arc::new(FakeSecrets::default());
        let session = store(Arc::clone(&secrets));
        session.save(b"token").expect("it saves");
        session.clear().expect("it clears");
        assert!(secrets.stored().is_empty());
        assert_eq!(session.load().expect("it loads"), None);
    }

    /// The blob is a secret: what goes into the store must not be the plain bytes, so a
    /// platform that (wrongly) logged a key's value would not print a token.
    #[test]
    fn the_stored_value_is_not_the_plain_blob() {
        let secrets = Arc::new(FakeSecrets::default());
        store(Arc::clone(&secrets))
            .save(b"refresh-token-12345")
            .expect("it saves");
        let (key, value) = secrets.stored().remove(0);
        assert_eq!(key, "tidal-session");
        assert!(!value.contains("refresh-token"));
    }

    #[test]
    fn an_unavailable_store_is_reported_and_not_hidden() {
        let secrets = Arc::new(FakeSecrets {
            values: Mutex::new(Vec::new()),
            fail: true,
        });
        let session = store(secrets);
        assert!(session.load().is_err());
        assert!(session.save(b"x").is_err());
    }
}
