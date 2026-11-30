/// Which part of the app an action belongs to.
///
/// What a palette uses as a section heading and what a mobile menu will use as a screen:
/// the grouping is in the registry so every shell draws the same one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ActionGroup {
    Playback,
    Navigate,
    View,
    Settings,
}

impl ActionGroup {
    pub const ALL: [Self; 4] = [Self::Playback, Self::Navigate, Self::View, Self::Settings];

    pub fn label(self) -> &'static str {
        match self {
            Self::Playback => "Playback",
            Self::Navigate => "Go to",
            Self::View => "Window",
            Self::Settings => "Settings",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_group_has_a_label() {
        for group in ActionGroup::ALL {
            assert!(!group.label().is_empty());
        }
    }
}
