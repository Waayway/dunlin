use crate::{KeyringBackend, StoreError};

/// The real backend: one entry in the OS keyring (Secret Service on Linux, the Keychain
/// on macOS, the Credential Manager on Windows).
///
/// Desktop only — see the `cfg` on the module in `lib.rs`. Android's secret storage is
/// the Keystore, reached through the FFI (phase 8e), so this type does not exist there
/// and a mobile caller is forced to hand in a store instead of silently getting one that
/// keeps nothing.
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
