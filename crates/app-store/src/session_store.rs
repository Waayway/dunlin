use crate::StoreError;

/// Persists one opaque, serialized session blob (login tokens — treat it as a secret:
/// never log it). `load` returns `None` when nothing has been saved yet.
pub trait SessionStore: Send + Sync {
    fn load(&self) -> Result<Option<Vec<u8>>, StoreError>;
    fn save(&self, blob: &[u8]) -> Result<(), StoreError>;
    fn clear(&self) -> Result<(), StoreError>;
}
