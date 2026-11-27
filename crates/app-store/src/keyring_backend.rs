use crate::StoreError;

/// The raw operations `KeyringStore` needs from an OS keyring. Exists as a trait (rather
/// than calling the `keyring` crate directly) so tests can inject a backend that fails,
/// to prove the fallback-to-file selection in `choose_store` without a real keyring
/// daemon on the test host.
pub trait KeyringBackend: Send + Sync {
    fn get(&self) -> Result<Option<Vec<u8>>, StoreError>;
    fn set(&self, blob: &[u8]) -> Result<(), StoreError>;
    fn delete(&self) -> Result<(), StoreError>;
}

/// The real backend: one entry in the OS keyring (secret-service on Linux).
pub struct SecretServiceBackend {
    entry: keyring::Entry,
}

impl SecretServiceBackend {
    pub fn new(service: &str, account: &str) -> Result<Self, StoreError> {
        let entry = keyring::Entry::new(service, account).map_err(keyring_err)?;
        Ok(Self { entry })
    }
}

impl KeyringBackend for SecretServiceBackend {
    fn get(&self) -> Result<Option<Vec<u8>>, StoreError> {
        match self.entry.get_secret() {
            Ok(blob) => Ok(Some(blob)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(keyring_err(err)),
        }
    }

    fn set(&self, blob: &[u8]) -> Result<(), StoreError> {
        self.entry.set_secret(blob).map_err(keyring_err)
    }

    fn delete(&self) -> Result<(), StoreError> {
        match self.entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(keyring_err(err)),
        }
    }
}

fn keyring_err(err: keyring::Error) -> StoreError {
    StoreError::Keyring(err.to_string())
}
