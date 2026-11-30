use std::fmt;

use serde::{Serialize, Serializer};

use crate::chord;
use crate::key_name::KeyName;
use crate::modifiers::{Modifiers, PrimaryName};

/// One key combination: the modifiers and the key.
///
/// `Copy` and `const`-constructible, so the action registry's defaults are `const` items
/// and a chord the user just pressed is the very same type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Shortcut {
    pub modifiers: Modifiers,
    pub key: KeyName,
}

impl Shortcut {
    pub const fn new(modifiers: Modifiers, key: KeyName) -> Self {
        Self { modifiers, key }
    }

    /// A bare key: `Space`, `N`, `←`.
    pub const fn plain(key: &str) -> Self {
        Self::new(Modifiers::NONE, KeyName::new(key))
    }

    /// Ctrl (Cmd on macOS) plus a key.
    pub const fn primary(key: &str) -> Self {
        Self::new(Modifiers::PRIMARY, KeyName::new(key))
    }

    /// Alt plus a key.
    pub const fn alt(key: &str) -> Self {
        Self::new(Modifiers::ALT, KeyName::new(key))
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
        parts.push(self.key.label());
        parts.join("+")
    }

    /// Whether a focused text box must swallow this chord instead of the app acting on
    /// it. A bare letter, digit or arrow is indistinguishable from typing; a function key
    /// never is, and anything held with a modifier is not typed text either.
    pub fn blocked_by_typing(self) -> bool {
        self.modifiers.is_empty() && !self.key.is_function_key()
    }

    /// The canonical text form, the one a settings file holds: see [`chord::format`].
    pub fn to_chord(self) -> String {
        chord::format(self)
    }
}

impl fmt::Display for Shortcut {
    /// The *human* spelling, because this is what a label, a tooltip and a log line
    /// want. The file form is [`Shortcut::to_chord`].
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label())
    }
}

impl Serialize for Shortcut {
    /// As the canonical chord string, so a settings file reads `"mod+k"` rather than a
    /// nested object of three bools and a name.
    ///
    /// There is deliberately no `Deserialize`: a chord that cannot be parsed must cost
    /// its own entry and nothing more, so readers go through [`chord::parse`] and drop
    /// the entry rather than failing the whole document (which would throw away every
    /// other setting in the file with it).
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_chord())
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
        let label = palette.label();
        assert!(label == "Ctrl+K" || label == "Cmd+K", "{label}");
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

    #[test]
    fn every_modifier_held_at_once_reads_in_one_order() {
        let shortcut = Shortcut::new(
            Modifiers {
                primary: true,
                alt: true,
                shift: true,
            },
            KeyName::new("k"),
        );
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
    fn a_chord_serializes_as_its_canonical_string() {
        assert_eq!(
            serde_json::to_string(&Shortcut::primary("k")).unwrap(),
            "\"mod+k\""
        );
        assert_eq!(
            serde_json::to_string(&Shortcut::plain("space")).unwrap(),
            "\"space\""
        );
    }

    #[test]
    fn the_case_of_a_written_down_key_does_not_matter() {
        assert_eq!(Shortcut::plain("N"), Shortcut::plain("n"));
        assert_eq!(Shortcut::primary("K"), Shortcut::primary("k"));
    }
}
