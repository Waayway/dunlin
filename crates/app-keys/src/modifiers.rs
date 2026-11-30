/// Which modifiers a chord is held with.
///
/// `primary` is Ctrl on Linux and Windows and Cmd on macOS — one field rather than two,
/// because every shortcut that uses it means "the platform's own command modifier" and
/// nothing above this crate wants to care which key that is. The host decides at the two
/// edges: [`crate::Shortcut::label`] when it draws the hint, and the shell when it reads
/// a keystroke. Super (the Windows/Hyprland key) is read as `primary` too — see
/// [`crate::chord`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Modifiers {
    pub primary: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Modifiers {
    pub const NONE: Self = Self {
        primary: false,
        alt: false,
        shift: false,
    };

    pub const PRIMARY: Self = Self {
        primary: true,
        ..Self::NONE
    };

    pub const ALT: Self = Self {
        alt: true,
        ..Self::NONE
    };

    pub const SHIFT: Self = Self {
        shift: true,
        ..Self::NONE
    };

    pub fn is_empty(self) -> bool {
        self == Self::NONE
    }
}

/// What the platform's command modifier is called where a hint is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimaryName {
    Ctrl,
    Cmd,
}

impl PrimaryName {
    /// What this build's platform calls it.
    pub fn host() -> Self {
        if cfg!(target_os = "macos") {
            Self::Cmd
        } else {
            Self::Ctrl
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ctrl => "Ctrl",
            Self::Cmd => "Cmd",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn none_is_the_default_and_the_only_empty_set() {
        assert_eq!(Modifiers::default(), Modifiers::NONE);
        assert!(Modifiers::NONE.is_empty());
        assert!(!Modifiers::PRIMARY.is_empty());
        assert!(!Modifiers::ALT.is_empty());
        assert!(!Modifiers::SHIFT.is_empty());
    }

    /// The host spelling is one of the two, whichever platform the test runs on — the
    /// point being that it never falls back to a third name.
    #[test]
    fn the_host_modifier_is_named_ctrl_or_cmd() {
        assert!(matches!(
            PrimaryName::host(),
            PrimaryName::Ctrl | PrimaryName::Cmd
        ));
    }
}
