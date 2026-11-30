use std::fmt;

/// Which modifiers a shortcut is held with.
///
/// `primary` is Ctrl on Linux and Windows and Cmd on macOS — one field rather than two,
/// because every shortcut that uses it means "the platform's own command modifier" and
/// nothing in the registry wants to care which key that is. The host decides at the two
/// edges: [`Shortcut::label`] when it draws the hint, and the shell when it reads a
/// keystroke.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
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

    pub fn is_empty(self) -> bool {
        self == Self::NONE
    }
}

/// What the platform's command modifier is called where the hint is drawn.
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

    fn as_str(self) -> &'static str {
        match self {
            Self::Ctrl => "Ctrl",
            Self::Cmd => "Cmd",
        }
    }
}

/// One key combination: the modifiers and the key, named the way gpui names keys
/// (`"f"`, `"space"`, `"left"`, `"f11"`, `","`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub modifiers: Modifiers,
    pub key: &'static str,
}

impl Shortcut {
    /// A bare key: `Space`, `N`, `←`.
    pub const fn plain(key: &'static str) -> Self {
        Self {
            modifiers: Modifiers::NONE,
            key,
        }
    }

    /// Ctrl (Cmd on macOS) plus a key.
    pub const fn primary(key: &'static str) -> Self {
        Self {
            modifiers: Modifiers {
                primary: true,
                alt: false,
                shift: false,
            },
            key,
        }
    }

    /// Alt plus a key.
    pub const fn alt(key: &'static str) -> Self {
        Self {
            modifiers: Modifiers {
                primary: false,
                alt: true,
                shift: false,
            },
            key,
        }
    }

    /// The hint as the user's own platform spells it.
    pub fn label(self) -> String {
        self.label_with(PrimaryName::host())
    }

    /// The hint with the command modifier named explicitly — what the tests pin down, so
    /// the formatting is proven on a Linux agent host for the Mac spelling too.
    pub fn label_with(self, primary: PrimaryName) -> String {
        let mut parts = Vec::new();
        if self.modifiers.primary {
            parts.push(primary.as_str().to_string());
        }
        if self.modifiers.alt {
            parts.push("Alt".to_string());
        }
        if self.modifiers.shift {
            parts.push("Shift".to_string());
        }
        parts.push(key_label(self.key));
        parts.join("+")
    }

    /// Whether a focused text box must swallow this shortcut instead of the app acting
    /// on it. A bare letter, digit or arrow is indistinguishable from typing; a function
    /// key never is, and anything held with a modifier is not typed text either.
    pub fn blocked_by_typing(self) -> bool {
        self.modifiers.is_empty() && !is_function_key(self.key)
    }
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label())
    }
}

/// `f1`..`f24`: a key that can never be part of typed text.
fn is_function_key(key: &str) -> bool {
    let Some(number) = key.strip_prefix('f') else {
        return false;
    };
    !number.is_empty() && number.chars().all(|digit| digit.is_ascii_digit())
}

/// gpui's key name as a human reads it: arrows as arrows, everything else capitalised.
fn key_label(key: &str) -> String {
    match key {
        "left" => "←".to_string(),
        "right" => "→".to_string(),
        "up" => "↑".to_string(),
        "down" => "↓".to_string(),
        "space" => "Space".to_string(),
        "enter" => "Enter".to_string(),
        "escape" => "Esc".to_string(),
        _ => {
            let mut chars = key.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hint_names_the_platforms_own_command_modifier() {
        let palette = Shortcut::primary("k");
        assert_eq!(palette.label_with(PrimaryName::Ctrl), "Ctrl+K");
        assert_eq!(palette.label_with(PrimaryName::Cmd), "Cmd+K");
    }

    #[test]
    fn keys_are_spelled_the_way_a_user_reads_them() {
        assert_eq!(Shortcut::plain("space").label(), "Space");
        assert_eq!(Shortcut::plain("f11").label(), "F11");
        assert_eq!(Shortcut::plain("n").label(), "N");
        assert_eq!(Shortcut::alt("left").label(), "Alt+←");
        assert_eq!(
            Shortcut::primary(",").label_with(PrimaryName::Ctrl),
            "Ctrl+,"
        );
    }

    /// The host spelling is one of the two, whichever platform the test runs on — the
    /// point being that `label` never falls back to a third name.
    #[test]
    fn the_host_modifier_is_named_ctrl_or_cmd() {
        assert!(matches!(
            PrimaryName::host(),
            PrimaryName::Ctrl | PrimaryName::Cmd
        ));
        let label = Shortcut::primary("k").label();
        assert!(label == "Ctrl+K" || label == "Cmd+K", "{label}");
    }

    #[test]
    fn every_modifier_held_at_once_reads_in_one_order() {
        let shortcut = Shortcut {
            modifiers: Modifiers {
                primary: true,
                alt: true,
                shift: true,
            },
            key: "k",
        };
        assert_eq!(shortcut.label_with(PrimaryName::Ctrl), "Ctrl+Alt+Shift+K");
    }

    /// The guard every plain-letter shortcut depends on: typing "n" in the search box
    /// must not skip the track, while F11 is never typed text.
    #[test]
    fn only_a_bare_non_function_key_is_blocked_by_typing() {
        assert!(Shortcut::plain("n").blocked_by_typing());
        assert!(Shortcut::plain("space").blocked_by_typing());
        assert!(Shortcut::plain("left").blocked_by_typing());
        assert!(!Shortcut::plain("f11").blocked_by_typing());
        assert!(!Shortcut::primary("f").blocked_by_typing());
        assert!(!Shortcut::alt("left").blocked_by_typing());
    }

    #[test]
    fn f_the_letter_is_not_a_function_key() {
        assert!(!is_function_key("f"));
        assert!(!is_function_key("flat"));
        assert!(is_function_key("f1"));
        assert!(is_function_key("f12"));
    }
}
