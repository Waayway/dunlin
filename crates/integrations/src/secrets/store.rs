use crate::secrets::SecretError;

/// Reads and writes the small secrets the integrations need (a ListenBrainz user token, a
/// Last.fm session key) under a string key.
///
/// The app implements this on the OS keyring; tests use `MemorySecretStore`. Implementors
/// must never write a value to a log or to a plain file in a shared location, and `get`
/// returns `Ok(None)` for "not stored yet" rather than an error.
pub trait SecretStore: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError>;
    fn set(&self, key: &str, value: &str) -> Result<(), SecretError>;
    fn delete(&self, key: &str) -> Result<(), SecretError>;
}
