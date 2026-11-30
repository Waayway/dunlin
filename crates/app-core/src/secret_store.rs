use crate::SecretError;

/// Reads and writes the small secrets the app needs (a ListenBrainz user token, a
/// Last.fm session key) under a string key.
///
/// It lives in `app-core` because every platform needs it and no platform's answer is in
/// this crate: desktop implements it on the OS keyring (`dunlin::OsKeyringSecretStore`),
/// Android will implement it on the Keystore through the FFI (phase 8e), and tests use
/// `MemorySecretStore`. The key names belong to whoever owns the secret, e.g.
/// `integrations::keys`.
///
/// Implementors must never write a value to a log or to a plain file in a shared
/// location, and `get` returns `Ok(None)` for "not stored yet" rather than an error.
pub trait SecretStore: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError>;
    fn set(&self, key: &str, value: &str) -> Result<(), SecretError>;
    fn delete(&self, key: &str) -> Result<(), SecretError>;
}
