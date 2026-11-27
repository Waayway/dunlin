use crate::{KeyringBackend, SessionStore, StoreError};

/// A `SessionStore` backed by the OS keyring.
pub struct KeyringStore {
    backend: Box<dyn KeyringBackend>,
}

impl KeyringStore {
    pub fn new(backend: Box<dyn KeyringBackend>) -> Self {
        Self { backend }
    }
}

impl SessionStore for KeyringStore {
    fn load(&self) -> Result<Option<Vec<u8>>, StoreError> {
        self.backend.get()
    }

    fn save(&self, blob: &[u8]) -> Result<(), StoreError> {
        self.backend.set(blob)
    }

    fn clear(&self) -> Result<(), StoreError> {
        self.backend.delete()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[derive(Default)]
    struct FakeBackend {
        blob: Mutex<Option<Vec<u8>>>,
    }

    impl KeyringBackend for FakeBackend {
        fn get(&self) -> Result<Option<Vec<u8>>, StoreError> {
            Ok(self.blob.lock().unwrap().clone())
        }

        fn set(&self, blob: &[u8]) -> Result<(), StoreError> {
            *self.blob.lock().unwrap() = Some(blob.to_vec());
            Ok(())
        }

        fn delete(&self) -> Result<(), StoreError> {
            *self.blob.lock().unwrap() = None;
            Ok(())
        }
    }

    #[test]
    fn delegates_round_trip_to_the_backend() {
        let store = KeyringStore::new(Box::new(FakeBackend::default()));
        assert_eq!(store.load().unwrap(), None);

        store.save(b"secret-blob").unwrap();
        assert_eq!(store.load().unwrap(), Some(b"secret-blob".to_vec()));

        store.clear().unwrap();
        assert_eq!(store.load().unwrap(), None);
    }
}
