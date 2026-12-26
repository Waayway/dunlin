mod chooser;
mod error;
mod file_store;
mod keyring_backend;
#[cfg(not(target_os = "android"))]
mod keyring_persistence;
mod keyring_store;
mod memory_store;
#[cfg(not(target_os = "android"))]
mod secret_service_backend;
mod secret_session_store;
mod session_store;

pub use chooser::{choose_store, choose_store_or_memory};
#[cfg(not(target_os = "android"))]
pub use chooser::open_default_store;
pub use error::StoreError;
pub use file_store::FileStore;
pub use keyring_backend::KeyringBackend;
#[cfg(not(target_os = "android"))]
pub use keyring_persistence::{keyring_backend_name, keyring_is_persistent};
pub use keyring_store::KeyringStore;
pub use memory_store::MemoryStore;
#[cfg(not(target_os = "android"))]
pub use secret_service_backend::SecretServiceBackend;
pub use secret_session_store::SecretSessionStore;
pub use session_store::SessionStore;
