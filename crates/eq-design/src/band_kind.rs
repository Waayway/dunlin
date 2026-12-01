use serde::{Deserialize, Serialize};

/// Which shape a band draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BandKind {
    /// A symmetric bump or dip centred on `frequency_hz`, `q` wide.
    #[default]
    Peak,
    /// Settles at `gain_db` well below `frequency_hz` and at 0 dB well above it.
    LowShelf,
    /// Settles at `gain_db` well above `frequency_hz` and at 0 dB well below it.
    HighShelf,
    /// A second-order low-pass: passes everything below `frequency_hz` and rolls the
    /// rest off. `q` sets the resonance at the corner; 0.707 is the flattest
    /// (Butterworth) response, higher peaks before it rolls off.
    LowPass,
    /// The high-pass mirror of [`BandKind::LowPass`]: passes everything above
    /// `frequency_hz`.
    HighPass,
}

impl BandKind {
    /// Every kind, in the order the settings page's segmented control shows them.
    pub const ALL: [Self; 5] = [
        Self::Peak,
        Self::LowShelf,
        Self::HighShelf,
        Self::LowPass,
        Self::HighPass,
    ];

    /// The segmented control's label for this kind.
    pub fn label(self) -> &'static str {
        match self {
            Self::Peak => "Peak",
            Self::LowShelf => "Low shelf",
            Self::HighShelf => "High shelf",
            Self::LowPass => "Low-pass",
            Self::HighPass => "High-pass",
        }
    }

    /// Whether this kind's `gain_db` means anything. A cutoff slope has no "how far up
    /// or down", only how sharp its knee is — [`BandKind::LowPass`] and
    /// [`BandKind::HighPass`] ignore gain entirely, in [`crate::design`] and everywhere
    /// else a caller has to decide whether a gain control applies.
    pub fn uses_gain(self) -> bool {
        matches!(self, Self::Peak | Self::LowShelf | Self::HighShelf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_peak() {
        assert_eq!(BandKind::default(), BandKind::Peak);
    }

    #[test]
    fn every_kind_has_a_label_and_an_opinion_about_gain() {
        assert_eq!(BandKind::ALL.len(), 5);
        for kind in BandKind::ALL {
            assert!(!kind.label().is_empty(), "{kind:?} has no label");
        }
        assert!(BandKind::Peak.uses_gain());
        assert!(BandKind::LowShelf.uses_gain());
        assert!(BandKind::HighShelf.uses_gain());
        assert!(!BandKind::LowPass.uses_gain());
        assert!(!BandKind::HighPass.uses_gain());
    }

    #[test]
    fn the_kind_round_trips_through_json_in_snake_case() {
        let text = serde_json::to_string(&BandKind::HighShelf).unwrap();
        assert_eq!(text, "\"high_shelf\"");
        assert_eq!(
            serde_json::from_str::<BandKind>(&text).unwrap(),
            BandKind::HighShelf
        );
    }
}
