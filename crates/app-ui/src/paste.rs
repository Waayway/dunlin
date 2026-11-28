use gpui::Keystroke;

/// True for the platform paste shortcuts: Ctrl+V (Linux/Windows), Cmd+V (macOS) and
/// Shift+Insert (the classic X11/Windows alternative).
pub fn is_paste(keystroke: &Keystroke) -> bool {
    let modifiers = keystroke.modifiers;
    match keystroke.key.as_str() {
        "v" => (modifiers.control || modifiers.platform) && !modifiers.alt,
        "insert" => modifiers.shift && !modifiers.control && !modifiers.platform,
        _ => false,
    }
}

/// Turns clipboard text into what a one-line input should receive: control characters
/// (newlines, tabs) are dropped and the ends are trimmed. A copied URL often carries a
/// trailing newline or surrounding spaces.
pub fn single_line(clipboard: &str) -> String {
    clipboard
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

/// What one keystroke meant for a one-line text input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextKey {
    /// The text was edited (typed character, backspace, paste).
    Changed,
    /// Enter: the caller should act on the text.
    Submit,
    /// Escape: the caller should clear or close.
    Cancel,
    /// A shortcut, or a key with no text meaning — left alone, so the shell's own
    /// shortcuts still see it.
    Ignored,
}

/// Applies one keystroke to `text`: the single place every one-line input in the shell
/// (the search box, the login redirect-url box, the new-playlist name box) gets its
/// typing, backspace and paste behaviour from.
pub fn apply_key(text: &mut String, keystroke: &Keystroke, clipboard: Option<String>) -> TextKey {
    let modifiers = keystroke.modifiers;
    if is_paste(keystroke) {
        if let Some(pasted) = clipboard {
            text.push_str(&single_line(&pasted));
        }
        return TextKey::Changed;
    }
    match keystroke.key.as_str() {
        "backspace" => {
            text.pop();
            TextKey::Changed
        }
        "escape" => TextKey::Cancel,
        "enter" => TextKey::Submit,
        _ if modifiers.control || modifiers.alt || modifiers.platform || modifiers.function => {
            TextKey::Ignored
        }
        _ => match &keystroke.key_char {
            Some(chars) => {
                text.push_str(chars);
                TextKey::Changed
            }
            None => TextKey::Ignored,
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

    #[test]
    fn ctrl_v_and_cmd_v_paste() {
        assert!(is_paste(&key("v", Modifiers::control())));
        assert!(is_paste(&key("v", Modifiers::command())));
    }

    #[test]
    fn shift_insert_pastes() {
        assert!(is_paste(&key("insert", Modifiers::shift())));
    }

    #[test]
    fn plain_v_and_other_combos_do_not_paste() {
        assert!(!is_paste(&key("v", Modifiers::default())));
        assert!(!is_paste(&key("c", Modifiers::control())));
        assert!(!is_paste(&key("v", Modifiers::alt())));
        assert!(!is_paste(&key("insert", Modifiers::default())));
    }

    fn typed(key: &str, char: &str) -> Keystroke {
        Keystroke {
            modifiers: Modifiers::default(),
            key: key.to_string(),
            key_char: Some(char.to_string()),
        }
    }

    #[test]
    fn typing_appends_and_backspace_removes() {
        let mut text = String::new();
        assert_eq!(
            apply_key(&mut text, &typed("a", "a"), None),
            TextKey::Changed
        );
        apply_key(&mut text, &typed("b", "b"), None);
        assert_eq!(text, "ab");
        assert_eq!(
            apply_key(&mut text, &key("backspace", Modifiers::default()), None),
            TextKey::Changed
        );
        assert_eq!(text, "a");
    }

    #[test]
    fn enter_submits_and_escape_cancels_without_editing() {
        let mut text = "keep".to_string();
        assert_eq!(
            apply_key(&mut text, &key("enter", Modifiers::default()), None),
            TextKey::Submit
        );
        assert_eq!(
            apply_key(&mut text, &key("escape", Modifiers::default()), None),
            TextKey::Cancel
        );
        assert_eq!(text, "keep");
    }

    #[test]
    fn paste_inserts_one_line_of_the_clipboard() {
        let mut text = "a".to_string();
        assert_eq!(
            apply_key(
                &mut text,
                &key("v", Modifiers::control()),
                Some(" b\nc ".to_string())
            ),
            TextKey::Changed
        );
        assert_eq!(text, "abc");
    }

    #[test]
    fn a_shortcut_is_left_for_the_shell_to_handle() {
        let mut text = "a".to_string();
        assert_eq!(
            apply_key(&mut text, &key("q", Modifiers::control()), None),
            TextKey::Ignored
        );
        assert_eq!(text, "a");
    }

    #[test]
    fn a_key_with_no_character_does_nothing() {
        let mut text = "a".to_string();
        assert_eq!(
            apply_key(&mut text, &key("f5", Modifiers::default()), None),
            TextKey::Ignored
        );
        assert_eq!(text, "a");
    }

    #[test]
    fn single_line_strips_newlines_and_trims() {
        assert_eq!(
            single_line("  https://tidal.com/android/login/auth?code=abc \r\n"),
            "https://tidal.com/android/login/auth?code=abc"
        );
        assert_eq!(single_line("a\nb\tc"), "abc");
        assert_eq!(single_line(""), "");
    }
}
