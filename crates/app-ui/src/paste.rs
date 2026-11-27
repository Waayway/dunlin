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
