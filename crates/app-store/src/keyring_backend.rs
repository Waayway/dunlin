use crate::StoreError;

/// The raw operations `KeyringStore` needs from an OS keyring. Exists as a trait (rather
/// than calling the `keyring` crate directly) so tests can inject a backend that fails,
/// to prove the fallback-to-file selection in `choose_store` without a real keyring
/// daemon on the test host.
///
/// The trait is platform-free and compiles everywhere; the `keyring`-backed
/// implementation is `SecretServiceBackend`, which is desktop-only.
pub trait KeyringBackend: Send + Sync {
    fn get(&self) -> Result<Option<Vec<u8>>, StoreError>;
    fn set(&self, blob: &[u8]) -> Result<(), StoreError>;
    fn delete(&self) -> Result<(), StoreError>;
}
