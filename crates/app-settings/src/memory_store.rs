use std::sync::Mutex;

use crate::error::SettingsError;
use crate::queue_snapshot::QueueSnapshot;
use crate::settings::Settings;
use crate::store::SettingsStore;

/// A `SettingsStore` that never touches disk: `--fake` mode and tests.
#[derive(Default)]
pub struct MemoryStore {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    settings: Option<Settings>,
    queue: Option<QueueSnapshot>,
    saves: usize,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts out holding `settings`, as if they had been saved before.
    pub fn with_settings(settings: Settings) -> Self {
        Self {
            inner: Mutex::new(Inner {
                settings: Some(settings),
                queue: None,
                saves: 0,
            }),
        }
    }

    /// How many times `save` has been called — what a debounce test asserts on.
    pub fn save_count(&self) -> usize {
        self.lock().saves
    }

    /// `Mutex` poisoning is not a reason to fail here: the data behind it is plain
    /// settings, so a panic in another thread's closure leaves it perfectly usable.
    /// (Same approach as `playback::StateHub`.)
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

impl SettingsStore for MemoryStore {
    fn load(&self) -> Settings {
        self.lock().settings.clone().unwrap_or_default()
    }

    fn save(&self, settings: &Settings) -> Result<(), SettingsError> {
        let mut inner = self.lock();
        inner.settings = Some(settings.clone().sanitized());
        inner.saves += 1;
        Ok(())
    }

    fn load_queue(&self) -> Option<QueueSnapshot> {
        self.lock().queue.clone()
    }

    fn save_queue(&self, snapshot: &QueueSnapshot) -> Result<(), SettingsError> {
        self.lock().queue = Some(snapshot.clone());
        Ok(())
    }

    fn clear_queue(&self) -> Result<(), SettingsError> {
        self.lock().queue = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use app_core::QualityPreference;

    use super::*;

    #[test]
    fn starts_empty_and_round_trips_a_save() {
        let store = MemoryStore::new();
        assert_eq!(store.load(), Settings::default());
        assert_eq!(store.save_count(), 0);

        let settings = Settings {
            quality: QualityPreference::High,
            ..Settings::default()
        };
        store.save(&settings).unwrap();
        assert_eq!(store.load(), settings);
        assert_eq!(store.save_count(), 1);
    }

    #[test]
    fn saving_sanitizes_like_the_file_store_does() {
        let store = MemoryStore::new();
        store
            .save(&Settings {
                replay_gain_pre_amp_db: f32::NAN,
                ..Settings::default()
            })
            .unwrap();
        assert_eq!(store.load().replay_gain_pre_amp_db, 0.0);
    }

    #[test]
    fn preloaded_settings_are_what_loads() {
        let settings = Settings {
            restore_queue: false,
            ..Settings::default()
        };
        let store = MemoryStore::with_settings(settings.clone());
        assert_eq!(store.load(), settings);
    }
}
