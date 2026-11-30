use std::collections::HashMap;
use std::sync::Mutex;

use crate::{SecretError, SecretStore};

/// An in-memory `SecretStore` for tests: nothing survives the process, nothing touches
/// the OS keyring.
#[derive(Debug, Default)]
pub struct MemorySecretStore {
    values: Mutex<HashMap<String, String>>,
}

impl MemorySecretStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Pre-seeds a value, for tests that need a "token already stored" starting point.
    pub fn with(key: &str, value: &str) -> Self {
        let store = Self::new();
        let _ = store.set(key, value);
        store
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, String>> {
        match self.values.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

impl SecretStore for MemorySecretStore {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        Ok(self.lock().get(key).cloned())
    }

    fn set(&self, key: &str, value: &str) -> Result<(), SecretError> {
        self.lock().insert(key.to_string(), value.to_string());
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        self.lock().remove(key);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The real key names live with their owner (`integrations::keys`); this crate only
    // needs *some* keys to prove the store keeps them apart.
    const TOKEN: &str = "listenbrainz.user-token";
    const SESSION_KEY: &str = "lastfm.session-key";
    const USERNAME: &str = "lastfm.username";

    #[test]
    fn round_trips_and_deletes_a_value() {
        let store = MemorySecretStore::new();
        assert_eq!(store.get(TOKEN).unwrap(), None);

        store.set(TOKEN, "a-token").unwrap();
        assert_eq!(store.get(TOKEN).unwrap().as_deref(), Some("a-token"));

        store.delete(TOKEN).unwrap();
        assert_eq!(store.get(TOKEN).unwrap(), None);
    }

    #[test]
    fn with_seeds_one_key() {
        let store = MemorySecretStore::with(SESSION_KEY, "session");
        assert_eq!(store.get(SESSION_KEY).unwrap().as_deref(), Some("session"));
        assert_eq!(store.get(USERNAME).unwrap(), None);
    }
}
