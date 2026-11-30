use std::sync::Arc;

use app_core::{SecretError, SecretStore};

use crate::error::DunlinError;

/// The platform's secret store, implemented on the foreign side: the Android Keystore
/// (`EncryptedSharedPreferences` or a `KeyStore`-wrapped key) and the Apple Keychain
/// (phase 8e). Rust never sees the storage, only this trait.
///
/// `get` returns `None` for "not stored yet" — that is a normal answer and must not be
/// an error, which is the one thing an implementor usually gets wrong. An implementation
/// must never write a value to a log.
#[uniffi::export(with_foreign)]
pub trait SecretStoreCallback: Send + Sync {
    fn get(&self, key: String) -> Result<Option<String>, DunlinError>;
    fn set(&self, key: String, value: String) -> Result<(), DunlinError>;
    fn delete(&self, key: String) -> Result<(), DunlinError>;
}

/// A [`SecretStoreCallback`] as the [`SecretStore`] the shared core is written against.
///
/// The whole of phase 8e's Rust side: the core asks `app_core::SecretStore` for a
/// ListenBrainz token exactly as it does on a desktop, and on mobile the answer comes
/// back out of Kotlin or Swift. Nothing else in the core knows the difference.
pub struct ForeignSecretStore {
    callback: Arc<dyn SecretStoreCallback>,
}

impl ForeignSecretStore {
    /// Named `wrap` rather than `new` because it hands back the *trait object* the core
    /// holds, not a `Self`: there is no reason for anything to name this type.
    pub fn wrap(callback: Arc<dyn SecretStoreCallback>) -> Arc<dyn SecretStore> {
        Arc::new(Self { callback })
    }
}

impl SecretStore for ForeignSecretStore {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        self.callback.get(key.to_string()).map_err(backend)
    }

    fn set(&self, key: &str, value: &str) -> Result<(), SecretError> {
        self.callback
            .set(key.to_string(), value.to_string())
            .map_err(backend)
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        self.callback.delete(key.to_string()).map_err(backend)
    }
}

/// A failure from the foreign side, as a `SecretError`. The *message* is kept (it says
/// which keystore call failed) and never the value, so this stays safe to log.
fn backend(error: DunlinError) -> SecretError {
    SecretError::Backend(error.to_string())
}
