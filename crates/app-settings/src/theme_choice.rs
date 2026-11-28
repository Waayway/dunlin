use serde::{Deserialize, Serialize};

/// Whether to follow the desktop's light/dark setting or override it. Lives here rather
/// than in `app-ui` because it is persisted: `app-ui` maps it onto a `Theme` and owns
/// the colours, this crate only owns the choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeChoice {
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "Follow the system",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    /// The order the settings page shows the choices in.
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_follows_the_system() {
        assert_eq!(ThemeChoice::default(), ThemeChoice::System);
    }

    #[test]
    fn round_trips_through_json_in_snake_case() {
        assert_eq!(
            serde_json::to_string(&ThemeChoice::Dark).unwrap(),
            "\"dark\""
        );
        assert_eq!(
            serde_json::from_str::<ThemeChoice>("\"system\"").unwrap(),
            ThemeChoice::System
        );
    }

    #[test]
    fn every_choice_is_offered_with_a_label() {
        assert_eq!(ThemeChoice::ALL.len(), 3);
        for choice in ThemeChoice::ALL {
            assert!(!choice.label().is_empty());
        }
    }
}
