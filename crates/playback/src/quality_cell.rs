use std::sync::atomic::{AtomicU8, Ordering};

use app_core::QualityPreference;

/// The live quality preference, shared between `EnginePlayer`'s `Player` methods and its
/// engine-event thread.
///
/// One `AtomicU8` rather than a `Mutex`: the preference is read on every stream resolve
/// (including from the prefetch path, which runs on the event thread) and written only
/// when the user moves the radio in the settings page, so a lock would be pure overhead —
/// and reading it must never be able to block the thread that reacts to engine events.
/// `QualityPreference::from_index` maps anything unexpected back to the default, so there
/// is no invalid state to represent.
pub(crate) struct QualityCell(AtomicU8);

impl QualityCell {
    pub(crate) fn new(preference: QualityPreference) -> Self {
        Self(AtomicU8::new(preference.as_index()))
    }

    pub(crate) fn get(&self) -> QualityPreference {
        QualityPreference::from_index(self.0.load(Ordering::Relaxed))
    }

    pub(crate) fn set(&self, preference: QualityPreference) {
        self.0.store(preference.as_index(), Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_every_preference() {
        let cell = QualityCell::new(QualityPreference::Max);
        assert_eq!(cell.get(), QualityPreference::Max);
        for preference in QualityPreference::ALL {
            cell.set(preference);
            assert_eq!(cell.get(), preference);
        }
    }

    #[test]
    fn a_change_is_visible_from_another_thread() {
        let cell = std::sync::Arc::new(QualityCell::new(QualityPreference::Max));
        cell.set(QualityPreference::Low);
        let reader = cell.clone();
        let seen = std::thread::spawn(move || reader.get()).join().unwrap();
        assert_eq!(seen, QualityPreference::Low);
    }
}
