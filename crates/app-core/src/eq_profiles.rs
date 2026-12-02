use std::collections::BTreeMap;

use crate::equalizer_settings::EqualizerSettings;
use crate::output_eq::OutputEq;
use crate::output_key::OutputKey;

/// How many outputs may have their own equalizer at once. Generous for anyone who
/// actually swaps between a handful of named outputs; past it the oldest profile is
/// dropped rather than the map growing without bound from, say, a different USB DAC
/// name every time a cable is moved to another port.
pub const MAX_OUTPUT_PROFILES: usize = 32;

/// The equalizer actually in force for `current_output`: that output's own profile if
/// it has one, else `default` (`Settings::equalizer`, which is always the fallback and
/// never moves to make room for a per-output profile).
///
/// `current_output: None` (the output is not known yet, or the host never calls
/// `set_active_output`) also resolves to `default` — the one answer that is right both
/// before the first `EngineEvent::OutputChanged` arrives and for a host that has no
/// concept of "current output" at all.
pub fn active_equalizer<'a>(
    default: &'a EqualizerSettings,
    output_equalizers: &'a BTreeMap<OutputKey, OutputEq>,
    current_output: Option<&OutputKey>,
) -> &'a EqualizerSettings {
    current_output
        .and_then(|key| output_equalizers.get(key))
        .map(|profile| &profile.settings)
        .unwrap_or(default)
}

/// Which profile the settings page's equalizer controls write to: the default, or one
/// particular output's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EqEditTarget {
    Default,
    Output(OutputKey),
}

impl EqEditTarget {
    /// What a fresh settings page should open on: the current output's own profile if
    /// it has one (so the knobs show what is actually playing), else the default.
    pub fn initial(current_output: Option<&OutputKey>, current_output_has_profile: bool) -> Self {
        match current_output {
            Some(key) if current_output_has_profile => Self::Output(key.clone()),
            _ => Self::Default,
        }
    }

    /// The output key this target edits, or `None` for [`EqEditTarget::Default`] — the
    /// same shape [`active_equalizer`]'s `current_output` takes, so a target resolves
    /// through that one function too (passing its own key instead of the current
    /// output's).
    pub fn output_key(&self) -> Option<&OutputKey> {
        match self {
            Self::Default => None,
            Self::Output(key) => Some(key),
        }
    }

    /// Whether this target has something to write to yet: `Default` always does
    /// (`Settings::equalizer`); `Output` only once its own profile has been created —
    /// before that there is nothing to edit (the panel shows the "use a separate EQ"
    /// prompt instead of the graph) and nothing to lose if the target is dropped.
    pub fn is_editable(&self, output_equalizers: &BTreeMap<OutputKey, OutputEq>) -> bool {
        match self {
            Self::Default => true,
            Self::Output(key) => output_equalizers.contains_key(key),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output_kind::OutputKind;

    fn profile(label: &str) -> OutputEq {
        OutputEq {
            label: label.to_string(),
            kind: OutputKind::Car,
            settings: EqualizerSettings::flat().with_preamp_db(-1.0),
            created_order: 0,
        }
    }

    #[test]
    fn no_current_output_resolves_to_the_default() {
        let default = EqualizerSettings::flat().with_preamp_db(-3.0);
        let map = BTreeMap::new();
        assert_eq!(active_equalizer(&default, &map, None), &default);
    }

    #[test]
    fn an_output_with_no_profile_resolves_to_the_default() {
        let default = EqualizerSettings::flat().with_preamp_db(-3.0);
        let map = BTreeMap::new();
        let key = OutputKey::new("car");
        assert_eq!(active_equalizer(&default, &map, Some(&key)), &default);
    }

    #[test]
    fn an_output_with_its_own_profile_resolves_to_it() {
        let default = EqualizerSettings::flat();
        let key = OutputKey::new("car");
        let mut map = BTreeMap::new();
        map.insert(key.clone(), profile("Car"));
        let resolved = active_equalizer(&default, &map, Some(&key));
        assert_eq!(resolved, &map[&key].settings);
        assert_ne!(resolved, &default);
    }

    #[test]
    fn a_different_outputs_profile_does_not_leak_into_this_one() {
        let default = EqualizerSettings::flat();
        let car = OutputKey::new("car");
        let headphones = OutputKey::new("headphones");
        let mut map = BTreeMap::new();
        map.insert(car.clone(), profile("Car"));
        assert_eq!(
            active_equalizer(&default, &map, Some(&headphones)),
            &default
        );
    }

    #[test]
    fn the_initial_target_prefers_the_current_outputs_own_profile() {
        let key = OutputKey::new("car");
        assert_eq!(
            EqEditTarget::initial(Some(&key), true),
            EqEditTarget::Output(key.clone())
        );
        assert_eq!(
            EqEditTarget::initial(Some(&key), false),
            EqEditTarget::Default
        );
        assert_eq!(EqEditTarget::initial(None, false), EqEditTarget::Default);
    }

    #[test]
    fn only_default_and_a_created_profile_are_editable() {
        let key = OutputKey::new("car");
        let mut map = BTreeMap::new();
        assert!(EqEditTarget::Default.is_editable(&map));
        assert!(!EqEditTarget::Output(key.clone()).is_editable(&map));
        map.insert(key.clone(), profile("Car"));
        assert!(EqEditTarget::Output(key).is_editable(&map));
    }
}
