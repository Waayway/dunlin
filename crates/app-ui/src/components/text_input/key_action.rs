use gpui::Keystroke;

/// Where a caret move goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    WordLeft,
    WordRight,
    Home,
    End,
}

/// What one keystroke means to a text input. Pure data, so the whole key map is
/// testable without a window — the component below only applies these to its
/// `TextBuffer` and its clipboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextAction {
    Insert(String),
    DeleteBackward,
    DeleteForward,
    DeleteWordBackward,
    DeleteWordForward,
    Move {
        to: Motion,
        extend: bool,
    },
    SelectAll,
    Copy,
    Cut,
    Paste,
    /// Enter: the owner acts on the value.
    Submit,
    /// Escape: the owner closes or reverts.
    Cancel,
    /// Not ours — left alone so the shell's own shortcuts still see it.
    Ignored,
}

/// Maps a keystroke to a [`TextAction`].
///
/// `platform` (Cmd on macOS) is accepted everywhere Ctrl is, so the same component works
/// on both without a second key map. The word-wise variants are Ctrl/Cmd+arrow and
/// Ctrl/Cmd+Backspace, which is what the brief asks for and what GTK apps do on Linux.
pub fn action_for(keystroke: &Keystroke) -> TextAction {
    let modifiers = keystroke.modifiers;
    let command = modifiers.control || modifiers.platform;
    let extend = modifiers.shift;

    match keystroke.key.as_str() {
        "left" if command => TextAction::Move {
            to: Motion::WordLeft,
            extend,
        },
        "right" if command => TextAction::Move {
            to: Motion::WordRight,
            extend,
        },
        "left" => TextAction::Move {
            to: Motion::Left,
            extend,
        },
        "right" => TextAction::Move {
            to: Motion::Right,
            extend,
        },
        "home" => TextAction::Move {
            to: Motion::Home,
            extend,
        },
        "end" => TextAction::Move {
            to: Motion::End,
            extend,
        },
        "backspace" if command => TextAction::DeleteWordBackward,
        "backspace" => TextAction::DeleteBackward,
        "delete" if command => TextAction::DeleteWordForward,
        "delete" => TextAction::DeleteForward,
        "escape" => TextAction::Cancel,
        "enter" => TextAction::Submit,
        "a" if command => TextAction::SelectAll,
        "c" if command => TextAction::Copy,
        "x" if command => TextAction::Cut,
        "v" if command && !modifiers.alt => TextAction::Paste,
        // The classic X11/Windows clipboard alternatives, which the box this replaces
        // already understood (`paste::is_paste`).
        "insert" if modifiers.shift && !command => TextAction::Paste,
        "insert" if command && !modifiers.shift => TextAction::Copy,
        // Anything else with a command modifier is a shell shortcut, not text.
        _ if command || modifiers.alt || modifiers.function => TextAction::Ignored,
        _ => match &keystroke.key_char {
            Some(text) if !text.is_empty() => TextAction::Insert(text.clone()),
            _ => TextAction::Ignored,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Modifiers;

    fn key(key: &str, modifiers: Modifiers) -> Keystroke {
        Keystroke {
            modifiers,
            key: key.to_string(),
            key_char: None,
        }
    }

    fn typed(key: &str, char: &str) -> Keystroke {
        Keystroke {
            modifiers: Modifiers::default(),
            key: key.to_string(),
            key_char: Some(char.to_string()),
        }
    }

    fn ctrl_shift() -> Modifiers {
        Modifiers {
            control: true,
            shift: true,
            ..Modifiers::default()
        }
    }

    #[test]
    fn a_printable_key_inserts_its_character() {
        assert_eq!(
            action_for(&typed("a", "a")),
            TextAction::Insert("a".to_string())
        );
        assert_eq!(
            action_for(&typed("space", " ")),
            TextAction::Insert(" ".to_string())
        );
        // Shift+letter is still just a character.
        let mut shifted = typed("a", "A");
        shifted.modifiers = Modifiers::shift();
        assert_eq!(action_for(&shifted), TextAction::Insert("A".to_string()));
    }

    #[test]
    fn a_key_with_no_character_is_left_alone() {
        assert_eq!(
            action_for(&key("f5", Modifiers::default())),
            TextAction::Ignored
        );
    }

    #[test]
    fn enter_submits_and_escape_cancels() {
        assert_eq!(
            action_for(&key("enter", Modifiers::default())),
            TextAction::Submit
        );
        assert_eq!(
            action_for(&key("escape", Modifiers::default())),
            TextAction::Cancel
        );
    }

    #[test]
    fn the_delete_keys_map_to_their_four_variants() {
        assert_eq!(
            action_for(&key("backspace", Modifiers::default())),
            TextAction::DeleteBackward
        );
        assert_eq!(
            action_for(&key("backspace", Modifiers::control())),
            TextAction::DeleteWordBackward
        );
        assert_eq!(
            action_for(&key("delete", Modifiers::default())),
            TextAction::DeleteForward
        );
        assert_eq!(
            action_for(&key("delete", Modifiers::control())),
            TextAction::DeleteWordForward
        );
    }

    #[test]
    fn arrows_move_and_shift_arrows_extend() {
        assert_eq!(
            action_for(&key("left", Modifiers::default())),
            TextAction::Move {
                to: Motion::Left,
                extend: false
            }
        );
        assert_eq!(
            action_for(&key("right", Modifiers::shift())),
            TextAction::Move {
                to: Motion::Right,
                extend: true
            }
        );
        assert_eq!(
            action_for(&key("home", Modifiers::shift())),
            TextAction::Move {
                to: Motion::Home,
                extend: true
            }
        );
        assert_eq!(
            action_for(&key("end", Modifiers::default())),
            TextAction::Move {
                to: Motion::End,
                extend: false
            }
        );
    }

    #[test]
    fn ctrl_arrows_move_by_word_and_keep_shift_meaning_extend() {
        assert_eq!(
            action_for(&key("left", Modifiers::control())),
            TextAction::Move {
                to: Motion::WordLeft,
                extend: false
            }
        );
        assert_eq!(
            action_for(&key("right", ctrl_shift())),
            TextAction::Move {
                to: Motion::WordRight,
                extend: true
            }
        );
    }

    #[test]
    fn the_clipboard_shortcuts_work_with_ctrl_and_with_cmd() {
        for modifiers in [Modifiers::control(), Modifiers::command()] {
            assert_eq!(action_for(&key("a", modifiers)), TextAction::SelectAll);
            assert_eq!(action_for(&key("c", modifiers)), TextAction::Copy);
            assert_eq!(action_for(&key("x", modifiers)), TextAction::Cut);
            assert_eq!(action_for(&key("v", modifiers)), TextAction::Paste);
        }
    }

    #[test]
    fn the_x11_clipboard_alternatives_still_work() {
        assert_eq!(
            action_for(&key("insert", Modifiers::shift())),
            TextAction::Paste
        );
        assert_eq!(
            action_for(&key("insert", Modifiers::control())),
            TextAction::Copy
        );
    }

    #[test]
    fn a_shell_shortcut_is_left_for_the_shell() {
        // Ctrl+Q (queue), Ctrl+F (search), Ctrl+, (settings) must still reach AppShell.
        for name in ["q", "f", "comma", "n", "p"] {
            assert_eq!(
                action_for(&key(name, Modifiers::control())),
                TextAction::Ignored
            );
        }
        assert_eq!(action_for(&key("v", Modifiers::alt())), TextAction::Ignored);
    }
}
