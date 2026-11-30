//! The key names the integrations store, plus a re-export of the shared secret store.
//!
//! The trait itself moved to `app-core` in phase 8a: it is the seam Android's Keystore
//! implementation plugs into (phase 8e), and nothing about it is integration-specific.
//! The re-export keeps `integrations::SecretStore` working for the callers that already
//! use it, so there is one name for the trait in this crate's own vocabulary.

pub mod keys;

pub use app_core::{MemorySecretStore, SecretError, SecretStore};
