use std::sync::Mutex;

use crate::{SessionStore, StoreError};

/// An in-memory `SessionStore` for tests: nothing survives the process.
#[derive(Default)]
pub struct MemoryStore {
    blob: Mutex<Option<Vec<u8>>>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Vec<u8>>> {
        match self.blob.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

impl SessionStore for MemoryStore {
    fn load(&self) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self.lock().clone())
    }

    fn save(&self, blob: &[u8]) -> Result<(), StoreError> {
        *self.lock() = Some(blob.to_vec());
        Ok(())
    }

    fn clear(&self) -> Result<(), StoreError> {
        *self.lock() = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_a_blob() {
        let store = MemoryStore::new();
        assert_eq!(store.load().unwrap(), None);

        store.save(b"secret-blob").unwrap();
        assert_eq!(store.load().unwrap(), Some(b"secret-blob".to_vec()));

        store.clear().unwrap();
        assert_eq!(store.load().unwrap(), None);
    }
}
