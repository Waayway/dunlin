//! The one place a chord becomes text and text becomes a chord.
//!
//! Two forms, one grammar:
//!
//! - **canonical** ([`format`]) — what the settings file holds: lowercase, modifiers in a
//!   fixed order, the command modifier written `mod` because it means "Ctrl here, Cmd on
//!   a Mac" and a file is not platform-specific. `"mod+k"`, `"alt+left"`, `"f11"`,
//!   `"space"`, `"mod+shift+plus"`.
//! - **human** ([`crate::Shortcut::label`]) — what the keyboard page and the palette draw:
//!   `"Ctrl+K"`, `"Cmd+K"`, `"Alt+←"`.
//!
//! [`parse`] reads both, and anything close enough to either: case is ignored, `+`, `-`
//! and a space all separate, and the modifier may be spelled Ctrl, Control, Cmd, Command,
//! ⌘, Super, Meta, Win or Mod. Super lands on the same `primary` as Ctrl deliberately —
//! the shell reads Ctrl and the platform key as one modifier (so Ctrl+K and Cmd+K are one
//! binding), and a chord that could be recorded but never fire would be a trap.
//!
//! Round-tripping is the property that matters, and `tests/round_trip.rs` holds it:
//! `parse(format(c)) == c` and `parse(label(c)) == c` for every chord, on either
//! platform's spelling.

use crate::key_name::KeyName;
use crate::modifiers::Modifiers;
use crate::shortcut::Shortcut;

/// Why a piece of text is not a chord.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChordError {
    #[error("a shortcut needs a key")]
    Empty,
    #[error("a shortcut needs a key, not only modifiers")]
    ModifiersOnly,
    #[error("{0} is not a modifier")]
    UnknownModifier(String),
    #[error("{0} is not a key this build can bind")]
    UnknownKey(String),
}

/// What separates the parts of a chord in text: all three, so `ctrl-k`, `Ctrl+K` and
/// `ctrl k` are the same chord.
const SEPARATORS: [char; 3] = ['+', '-', ' '];

/// The keys with a name of their own. Everything else is a single character
/// ([`PUNCTUATION`], a letter or a digit) or a function key.
const NAMED_KEYS: [&str; 18] = [
    "space",
    "enter",
    "escape",
    "tab",
    "backspace",
    "delete",
    "insert",
    "home",
    "end",
    "pageup",
    "pagedown",
    "left",
    "right",
    "up",
    "down",
    "capslock",
    "printscreen",
    "menu",
];

/// The single characters a chord's key may be, beyond letters and digits.
const PUNCTUATION: [char; 13] = [
    ',', '.', '/', ';', '\'', '[', ']', '\\', '`', '=', '-', '+', '*',
];

/// The spellings of one key that all mean the same key, including the two that cannot be
/// written as themselves in a chord (`+` and `-` are separators, so they are `plus` and
/// `minus`) and the arrows a label draws as glyphs.
const KEY_ALIASES: [(&str, &str); 22] = [
    ("esc", "escape"),
    ("return", "enter"),
    ("ret", "enter"),
    ("spacebar", "space"),
    ("del", "delete"),
    ("ins", "insert"),
    ("pgup", "pageup"),
    ("prior", "pageup"),
    ("pgdn", "pagedown"),
    ("pagedn", "pagedown"),
    ("print", "printscreen"),
    ("←", "left"),
    ("→", "right"),
    ("↑", "up"),
    ("↓", "down"),
    ("plus", "+"),
    ("minus", "-"),
    ("hyphen", "-"),
    ("comma", ","),
    ("period", "."),
    ("slash", "/"),
    ("backslash", "\\"),
];

/// The spellings of the command modifier. Super/Meta/Win are here for the reason in the
/// module doc: the shell cannot tell them from Ctrl.
const PRIMARY_NAMES: [&str; 10] = [
    "mod", "ctrl", "control", "ctl", "cmd", "command", "⌘", "super", "meta", "win",
];
const ALT_NAMES: [&str; 4] = ["alt", "option", "opt", "⌥"];
const SHIFT_NAMES: [&str; 2] = ["shift", "⇧"];

/// The canonical text of a chord: what the settings file is written with.
pub fn format(shortcut: Shortcut) -> String {
    let mut parts = Vec::new();
    if shortcut.modifiers.primary {
        parts.push("mod");
    }
    if shortcut.modifiers.alt {
        parts.push("alt");
    }
    if shortcut.modifiers.shift {
        parts.push("shift");
    }
    // `+` and `-` separate the parts, so a chord *on* one of them is written by name.
    let key = match shortcut.key.as_str() {
        "+" => "plus",
        "-" => "minus",
        other => other,
    };
    parts.push(key);
    parts.join("+")
}

/// A chord from text, in either form. See the module doc for what is accepted.
pub fn parse(text: &str) -> Result<Shortcut, ChordError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(ChordError::Empty);
    }
    let (held, key_text) = split_key(text);
    if held.is_empty() && is_modifier_name(&key_text.to_lowercase()) {
        return Err(ChordError::ModifiersOnly);
    }
    let mut modifiers = Modifiers::NONE;
    for name in held.split(SEPARATORS).filter(|part| !part.is_empty()) {
        let lowered = name.to_lowercase();
        if PRIMARY_NAMES.contains(&lowered.as_str()) {
            modifiers.primary = true;
        } else if ALT_NAMES.contains(&lowered.as_str()) {
            modifiers.alt = true;
        } else if SHIFT_NAMES.contains(&lowered.as_str()) {
            modifiers.shift = true;
        } else {
            return Err(ChordError::UnknownModifier(name.to_string()));
        }
    }
    let key = key(key_text).ok_or_else(|| ChordError::UnknownKey(key_text.to_string()))?;
    Ok(Shortcut::new(modifiers, key))
}

/// The key a name means, or `None` for a key no chord may use.
///
/// Public because a shell has the same job to do on a keystroke it has just read: the
/// platform's own name for the key goes through here, so `"ESC"`, `"esc"` and
/// `"escape"` are one key however the window system spelled it.
pub fn key(name: &str) -> Option<KeyName> {
    let lowered = name.trim().to_lowercase();
    if lowered.is_empty() || lowered.len() > KeyName::CAPACITY {
        return None;
    }
    let resolved = KEY_ALIASES
        .iter()
        .find(|(alias, _)| *alias == lowered)
        .map(|(_, canonical)| *canonical)
        .unwrap_or(lowered.as_str());
    let key = KeyName::new(resolved);
    is_bindable(key.as_str()).then_some(key)
}

/// Whether a (lowercased, canonical) key name is one a chord may be built on: a named
/// key, a function key, or a single letter, digit or punctuation character.
fn is_bindable(name: &str) -> bool {
    if NAMED_KEYS.contains(&name) || KeyName::new(name).is_function_key() {
        return true;
    }
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(only), None) => only.is_ascii_alphanumeric() || PUNCTUATION.contains(&only),
        _ => false,
    }
}

fn is_modifier_name(lowered: &str) -> bool {
    PRIMARY_NAMES.contains(&lowered)
        || ALT_NAMES.contains(&lowered)
        || SHIFT_NAMES.contains(&lowered)
}

/// Splits the modifiers from the key: everything after the last separator is the key,
/// except that a chord *ending* in a separator is a chord on that key (`"Ctrl++"` is Ctrl
/// plus the plus key, `"ctrl+-"` is Ctrl plus the minus key).
fn split_key(text: &str) -> (&str, &str) {
    if text.chars().count() == 1 {
        return ("", text);
    }
    match text.rfind(|character| SEPARATORS.contains(&character)) {
        // The separators are all one byte, so `at + 1` is a character boundary.
        Some(at) if at + 1 < text.len() => (&text[..at], &text[at + 1..]),
        Some(at) => (
            text[..at].trim_end_matches(|character| SEPARATORS.contains(&character)),
            &text[at..at + 1],
        ),
        None => ("", text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modifiers::PrimaryName;

    #[test]
    fn the_canonical_form_is_lowercase_and_in_one_order() {
        assert_eq!(format(Shortcut::primary("k")), "mod+k");
        assert_eq!(format(Shortcut::plain("space")), "space");
        assert_eq!(format(Shortcut::alt("left")), "alt+left");
        assert_eq!(
            format(Shortcut::new(
                Modifiers {
                    primary: true,
                    alt: true,
                    shift: true
                },
                KeyName::new("K")
            )),
            "mod+alt+shift+k"
        );
    }

    /// Ctrl, Cmd and Super are one modifier, so a file written on a Mac binds the same
    /// action here — and a Hyprland user who records Super+K gets a chord that fires.
    #[test]
    fn every_spelling_of_the_command_modifier_is_the_same_chord() {
        for text in [
            "mod+k",
            "ctrl+k",
            "Ctrl+K",
            "CTRL-K",
            "control k",
            "cmd+k",
            "Command+K",
            "⌘+k",
            "super+k",
            "meta+k",
            "win+k",
        ] {
            assert_eq!(parse(text), Ok(Shortcut::primary("k")), "{text}");
        }
    }

    #[test]
    fn a_label_parses_back_on_either_platforms_spelling() {
        let chord = Shortcut::new(
            Modifiers {
                primary: true,
                alt: false,
                shift: true,
            },
            KeyName::new("l"),
        );
        assert_eq!(parse(&chord.label_with(PrimaryName::Ctrl)), Ok(chord));
        assert_eq!(parse(&chord.label_with(PrimaryName::Cmd)), Ok(chord));
        assert_eq!(parse("Alt+←"), Ok(Shortcut::alt("left")));
    }

    #[test]
    fn a_key_that_is_also_a_separator_survives_both_forms() {
        let plus = Shortcut::primary("+");
        assert_eq!(format(plus), "mod+plus");
        assert_eq!(parse("mod+plus"), Ok(plus));
        assert_eq!(parse("Ctrl++"), Ok(plus));
        assert_eq!(parse("+"), Ok(Shortcut::plain("+")));

        let minus = Shortcut::primary("-");
        assert_eq!(format(minus), "mod+minus");
        assert_eq!(parse("ctrl+-"), Ok(minus));
        assert_eq!(parse("-"), Ok(Shortcut::plain("-")));
    }

    #[test]
    fn a_key_is_recognised_however_the_platform_spells_it() {
        assert_eq!(key("ESC"), key("escape"));
        assert_eq!(key("Return"), key("enter"));
        assert_eq!(key("←"), key("left"));
        assert_eq!(key("pgup"), key("pageup"));
        assert_eq!(
            key("f11").map(|key| key.as_str().to_string()),
            Some("f11".to_string())
        );
        assert_eq!(key("Comma"), key(","));
    }

    #[test]
    fn what_is_not_a_chord_says_which_part_is_wrong() {
        assert_eq!(parse(""), Err(ChordError::Empty));
        assert_eq!(parse("   "), Err(ChordError::Empty));
        assert_eq!(parse("ctrl"), Err(ChordError::ModifiersOnly));
        assert_eq!(parse("Shift"), Err(ChordError::ModifiersOnly));
        assert_eq!(
            parse("hyper+k"),
            Err(ChordError::UnknownModifier("hyper".to_string()))
        );
        assert_eq!(
            parse("ctrl+wibble"),
            Err(ChordError::UnknownKey("wibble".to_string()))
        );
        // A key name longer than one can be held is rejected, never shortened.
        assert!(matches!(
            parse("ctrl+thiskeydoesnotexistanywhere"),
            Err(ChordError::UnknownKey(_))
        ));
    }

    #[test]
    fn a_modifier_may_be_repeated_or_written_in_any_order() {
        let chord = Shortcut::new(
            Modifiers {
                primary: true,
                alt: true,
                shift: false,
            },
            KeyName::new("n"),
        );
        assert_eq!(parse("alt+ctrl+n"), Ok(chord));
        assert_eq!(parse("ctrl+alt+ctrl+n"), Ok(chord));
    }
}
