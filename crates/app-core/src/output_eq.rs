use serde::{Deserialize, Serialize};

use crate::equalizer_settings::EqualizerSettings;
use crate::output_kind::OutputKind;

/// A per-output equalizer profile, keyed by [`crate::OutputKey`] in
/// `Settings::output_equalizers`. The label and kind are copied in at creation time
/// (from the [`crate::OutputInfo`] the host reported) so the "outputs with their own
/// EQ" list can still name a car or a pair of headphones that is not connected right
/// now, without having to resolve the key back through a live device list.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OutputEq {
    pub label: String,
    pub kind: OutputKind,
    pub settings: EqualizerSettings,
    /// A monotonic creation order, used only to pick which profile to drop when the map
    /// is at [`crate::MAX_OUTPUT_PROFILES`] and a new one is created — see
    /// `app_settings::Settings::set_output_profile`. Not a "last used" timestamp (this
    /// crate has no clock dependency): oldest-created is a reasonable stand-in for
    /// oldest-unused at a cap this generous, and the owner can also remove a
    /// no-longer-connected output by hand from that same list.
    pub created_order: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_object_is_the_default() {
        assert_eq!(
            serde_json::from_str::<OutputEq>("{}").unwrap(),
            OutputEq::default()
        );
    }

    #[test]
    fn round_trips_through_json() {
        let profile = OutputEq {
            label: "Car".to_string(),
            kind: OutputKind::Car,
            settings: EqualizerSettings::flat().with_preamp_db(-2.0),
            created_order: 3,
        };
        let text = serde_json::to_string(&profile).unwrap();
        assert_eq!(serde_json::from_str::<OutputEq>(&text).unwrap(), profile);
    }
}
