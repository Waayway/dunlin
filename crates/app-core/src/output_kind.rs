use serde::{Deserialize, Serialize};

/// What kind of output an [`crate::OutputKey`] names — a hint for the icon/text the
/// settings page shows next to it, nothing more: resolution (`crate::active_equalizer`)
/// only ever keys off the [`crate::OutputKey`] itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputKind {
    Speaker,
    Wired,
    Bluetooth,
    Usb,
    Car,
    /// Whatever a future route Kotlin or `cpal` reports does not fit the above, and the
    /// floor an unrecognised value in a hand-edited or future-version file lands on
    /// (`#[serde(other)]` below is what makes that second part true).
    #[default]
    #[serde(other)]
    Other,
}

impl OutputKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Speaker => "Speaker",
            Self::Wired => "Wired",
            Self::Bluetooth => "Bluetooth",
            Self::Usb => "USB",
            Self::Car => "Car",
            Self::Other => "Other",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_a_label() {
        for kind in [
            OutputKind::Speaker,
            OutputKind::Wired,
            OutputKind::Bluetooth,
            OutputKind::Usb,
            OutputKind::Car,
            OutputKind::Other,
        ] {
            assert!(!kind.label().is_empty(), "{kind:?}");
        }
    }

    #[test]
    fn an_unrecognised_value_lands_on_other() {
        assert_eq!(
            serde_json::from_str::<OutputKind>("\"satellite\"").unwrap(),
            OutputKind::Other
        );
        assert_eq!(OutputKind::default(), OutputKind::Other);
    }

    #[test]
    fn round_trips_in_snake_case() {
        let text = serde_json::to_string(&OutputKind::Bluetooth).unwrap();
        assert_eq!(text, "\"bluetooth\"");
        assert_eq!(
            serde_json::from_str::<OutputKind>(&text).unwrap(),
            OutputKind::Bluetooth
        );
    }
}
