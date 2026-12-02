use std::collections::BTreeMap;
use std::sync::Mutex;

use app_core::{EqualizerSettings, OutputEq, OutputKey};

/// The live default equalizer plus every output's own profile, shared between
/// `EnginePlayer`'s `PlayerSettings::set_equalizer_profiles` (which writes it) and its
/// engine-event thread (which reads it to re-resolve whenever
/// `EngineEvent::OutputChanged` fires — see `events.rs`). A `Mutex` rather than the
/// single-atomic shape `CrossfadeCell`/`SpeedCell`/`QualityCell` use: a `BTreeMap` has
/// no atomic representation, and this is only read on an output change, not on every
/// position tick.
#[derive(Default)]
pub(crate) struct EqProfilesCell {
    inner: Mutex<(EqualizerSettings, BTreeMap<OutputKey, OutputEq>)>,
}

impl EqProfilesCell {
    pub(crate) fn set(
        &self,
        default: EqualizerSettings,
        output_equalizers: BTreeMap<OutputKey, OutputEq>,
    ) {
        *self.lock() = (default, output_equalizers);
    }

    pub(crate) fn get(&self) -> (EqualizerSettings, BTreeMap<OutputKey, OutputEq>) {
        self.lock().clone()
    }

    fn lock(
        &self,
    ) -> std::sync::MutexGuard<'_, (EqualizerSettings, BTreeMap<OutputKey, OutputEq>)> {
        match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_flat_with_no_output_profiles() {
        let cell = EqProfilesCell::default();
        let (default, map) = cell.get();
        assert_eq!(default, EqualizerSettings::flat());
        assert!(map.is_empty());
    }

    #[test]
    fn set_is_visible_from_another_thread() {
        let cell = std::sync::Arc::new(EqProfilesCell::default());
        let mut map = BTreeMap::new();
        map.insert(
            OutputKey::new("car"),
            OutputEq {
                settings: EqualizerSettings::flat().with_preamp_db(-2.0),
                ..OutputEq::default()
            },
        );
        cell.set(EqualizerSettings::flat().with_preamp_db(-1.0), map.clone());
        let reader = cell.clone();
        let (default, seen_map) = std::thread::spawn(move || reader.get()).join().unwrap();
        assert_eq!(default.preamp_db, -1.0);
        assert_eq!(seen_map, map);
    }
}
