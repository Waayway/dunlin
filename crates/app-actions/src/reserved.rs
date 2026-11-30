//! The chords no action may be bound to, and why.
//!
//! Two kinds are in here, and only two:
//!
//! - the keys the shell itself means something by whatever is on screen — Escape leaves
//!   the Now Playing view and closes a menu, a dialog and the palette; Enter picks the
//!   selected row; Tab moves the focus;
//! - the text-editing chords every text box in the app expects to own — select all,
//!   cut/copy/paste, undo/redo, and word-wise movement and deletion.
//!
//! What is deliberately **not** reserved: bare Backspace, Delete, Home and End. A chord
//! with no modifier already stands down while a text box has the focus
//! ([`Shortcut::blocked_by_typing`]), so binding one costs a text box nothing, and
//! reserving keys "just in case" would take choices away from the user for no gain.

use app_keys::{KeyName, Modifiers, Shortcut};

/// One chord that cannot be rebound, with the sentence the keyboard page shows when the
/// user presses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReservedChord {
    pub chord: Shortcut,
    /// Why, in words a user reads: "Escape closes menus and dialogs."
    pub reason: &'static str,
}

/// Every reserved chord. A `const` list, like the registry itself.
pub const RESERVED: &[ReservedChord] = &[
    ReservedChord {
        chord: Shortcut::plain("escape"),
        reason: "Escape closes a menu, a dialog, the command palette and the Now Playing view.",
    },
    ReservedChord {
        chord: Shortcut::plain("enter"),
        reason: "Enter runs the row a list or the command palette has selected.",
    },
    ReservedChord {
        chord: Shortcut::plain("tab"),
        reason: "Tab moves the keyboard focus between controls.",
    },
    ReservedChord {
        chord: Shortcut::new(Modifiers::SHIFT, KeyName::new("tab")),
        reason: "Shift+Tab moves the keyboard focus backwards.",
    },
    ReservedChord {
        chord: Shortcut::primary("a"),
        reason: "Select all, in every text box.",
    },
    ReservedChord {
        chord: Shortcut::primary("c"),
        reason: "Copy, in every text box.",
    },
    ReservedChord {
        chord: Shortcut::primary("x"),
        reason: "Cut, in every text box.",
    },
    ReservedChord {
        chord: Shortcut::primary("v"),
        reason: "Paste, in every text box.",
    },
    ReservedChord {
        chord: Shortcut::primary("z"),
        reason: "Undo, in every text box.",
    },
    ReservedChord {
        chord: Shortcut::new(
            Modifiers {
                primary: true,
                alt: false,
                shift: true,
            },
            KeyName::new("z"),
        ),
        reason: "Redo, in every text box.",
    },
    ReservedChord {
        chord: Shortcut::primary("y"),
        reason: "Redo, in every text box.",
    },
    ReservedChord {
        chord: Shortcut::primary("left"),
        reason: "Move the caret a word to the left, in every text box.",
    },
    ReservedChord {
        chord: Shortcut::primary("right"),
        reason: "Move the caret a word to the right, in every text box.",
    },
    ReservedChord {
        chord: Shortcut::primary("backspace"),
        reason: "Delete the word before the caret, in every text box.",
    },
];

/// The reservation a chord runs into, if it runs into one.
pub fn find(chord: Shortcut) -> Option<&'static ReservedChord> {
    RESERVED.iter().find(|held| held.chord == chord)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;

    #[test]
    fn the_keys_the_shell_and_the_text_boxes_own_are_reserved() {
        assert!(find(Shortcut::plain("escape")).is_some());
        assert!(find(Shortcut::primary("c")).is_some());
        assert!(find(Shortcut::primary("v")).is_some());
        assert!(find(Shortcut::primary("left")).is_some());
    }

    /// The ones the module doc says are *not* reserved, so the sentence stays true.
    #[test]
    fn a_bare_key_a_text_box_only_needs_while_typing_is_not_reserved() {
        for key in ["backspace", "delete", "home", "end", "space", "n", "left"] {
            assert!(
                find(Shortcut::plain(key)).is_none(),
                "{key} should be bindable"
            );
            assert!(
                Shortcut::plain(key).blocked_by_typing()
                    || Shortcut::plain(key).key.is_function_key(),
                "{key} is only safe to bind because typing swallows it"
            );
        }
    }

    /// The registry cannot ship a default the editor would then refuse to show as valid.
    #[test]
    fn no_default_binding_is_a_reserved_chord() {
        for (action, chord) in registry::shortcuts() {
            assert!(
                find(chord).is_none(),
                "{:?} defaults to the reserved {}",
                action.id,
                chord
            );
        }
    }

    #[test]
    fn every_reservation_says_why_in_a_sentence() {
        for held in RESERVED {
            assert!(held.reason.ends_with('.'), "{}", held.reason);
            assert!(held.reason.len() > 20, "{}", held.reason);
        }
    }

    #[test]
    fn no_chord_is_reserved_twice() {
        let mut chords: Vec<String> = RESERVED.iter().map(|held| held.chord.to_chord()).collect();
        chords.sort();
        chords.dedup();
        assert_eq!(chords.len(), RESERVED.len());
    }
}
