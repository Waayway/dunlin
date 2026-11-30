/// What happens when the queue runs out: nothing (`Off`), start over from the first
/// track (`All`), or play the current track again (`One`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    /// Every mode, in the order the cycling button walks them — the same reason
    /// [`crate::ShuffleMode::ALL`] exists: a list of choices is not a cycle.
    pub const ALL: [Self; 3] = [Self::Off, Self::All, Self::One];

    /// The mode one press of a single cycling repeat button moves to: off, all, one,
    /// off again — the order every other player uses.
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }

    /// A short glyph-plus-label for the repeat button, so the mode is readable without
    /// relying on an icon font.
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "↻ Off",
            Self::All => "↻ All",
            Self::One => "↻ One",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_cycles_through_every_mode_and_back() {
        assert_eq!(RepeatMode::Off.next(), RepeatMode::All);
        assert_eq!(RepeatMode::All.next(), RepeatMode::One);
        assert_eq!(RepeatMode::One.next(), RepeatMode::Off);
    }

    #[test]
    fn every_mode_has_its_own_label() {
        let labels = [RepeatMode::Off, RepeatMode::All, RepeatMode::One].map(RepeatMode::label);
        assert_eq!(labels.len(), 3);
        assert!(labels[0] != labels[1] && labels[1] != labels[2] && labels[0] != labels[2]);
    }

    #[test]
    fn the_default_is_off() {
        assert_eq!(RepeatMode::default(), RepeatMode::Off);
    }
}
