//! Resolving a keystroke against the keymap, so the app's shortcuts are *listed* — and
//! now rebindable — rather than written out once in a `match` and again in the help.

use app_actions::{Invocation, Modifiers, Shortcut, chord};
use gpui::{Context, Keystroke, Window};

use crate::app::AppShell;

impl AppShell {
    /// What a keystroke should run, or `None` for a key nothing is bound to.
    ///
    /// `typing` is "a text box has the focus", which is what makes the plain-letter
    /// shortcuts stand down ([`Shortcut::blocked_by_typing`]) while Ctrl+F and F11 still
    /// work mid-word. The rule is the chord's, not a list of keys, so it covers whatever
    /// the user has rebound as well as the defaults.
    pub(crate) fn action_for_keystroke(
        &self,
        keystroke: &Keystroke,
        typing: bool,
    ) -> Option<Invocation> {
        let shortcut = shortcut_for(keystroke)?;
        if typing && shortcut.blocked_by_typing() {
            return None;
        }
        let id = self.keymap().action_for(shortcut)?;
        let action = app_actions::find(id)?;
        // A shortcut whose action cannot run does nothing rather than falling through to
        // a less specific binding: Alt+← with no history left is not a seek.
        action
            .is_enabled(&self.action_context())
            .then(|| Invocation::new(action.id))
    }

    /// The whole window-wide keyboard: resolve, then run. Called from the shell's one
    /// `on_key_down`.
    pub(crate) fn handle_shortcut(
        &mut self,
        keystroke: &Keystroke,
        typing: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match self.action_for_keystroke(keystroke, typing) {
            Some(invocation) => {
                self.run_action(invocation, window, cx);
                true
            }
            None => false,
        }
    }
}

/// gpui's keystroke as a chord, or `None` for a press that cannot be one: a modifier on
/// its own, or a key no chord may be built on.
///
/// `primary` is Ctrl or the platform key (Cmd on macOS, Super elsewhere), so Ctrl+K and
/// Cmd+K both open the palette whichever desktop this runs on. That is the whole of the
/// app's macOS story for shortcuts: the registry's `Shortcut::primary(…)` table needs no
/// per-OS variant, and gpui's own `secondary-` spelling resolves to exactly the same
/// chord on all three (see the tests below).
///
/// The one thing the model cannot say is "Ctrl *and* Cmd": there is no separate `control`
/// flag, so macOS's Ctrl+Cmd+F collapses onto Cmd+F, which is already `GoSearch`. macOS
/// fullscreen is therefore left to the application menu's own gpui binding
/// (`crates/dunlin/src/menu_bar.rs`) rather than squeezed in here.
///
/// `function` is not part of a chord: F11 arrives as the key `"f11"` with no modifier, and
/// a laptop that needs Fn held to produce it must not look like a different binding.
///
/// The key goes through [`chord::key`] — the same door a chord read from the settings
/// file comes in by — so the platform's spelling, the file's spelling and the registry's
/// are one name. That is what lets the editor record *any* key rather than only the
/// fourteen the app shipped with.
pub(crate) fn shortcut_for(keystroke: &Keystroke) -> Option<Shortcut> {
    let modifiers = Modifiers {
        primary: keystroke.modifiers.control || keystroke.modifiers.platform,
        alt: keystroke.modifiers.alt,
        shift: keystroke.modifiers.shift,
    };
    Some(Shortcut::new(modifiers, chord::key(&keystroke.key)?))
}

#[cfg(test)]
mod tests {
    use app_actions::{ActionId, Keymap, shortcuts};

    use super::*;

    fn keystroke(text: &'static str) -> Keystroke {
        Keystroke::parse(text).expect("a keystroke the tests write themselves")
    }

    /// A press gpui reports for a key no chord can be built on, which `Keystroke::parse`
    /// would not accept as text.
    fn press(key: &str) -> Keystroke {
        Keystroke {
            modifiers: gpui::Modifiers::control(),
            key: key.to_string(),
            key_char: None,
        }
    }

    fn resolved(text: &'static str) -> Option<ActionId> {
        shortcut_for(&keystroke(text)).and_then(|chord| Keymap::defaults().action_for(chord))
    }

    /// Every key the registry binds is one this translation knows, or that shortcut
    /// could never fire however the user pressed it.
    #[test]
    fn every_bound_key_can_be_recognised() {
        for (action, shortcut) in shortcuts() {
            assert_eq!(
                chord::key(shortcut.key.as_str()),
                Some(shortcut.key),
                "{:?} is bound to {}, which `shortcut_for` cannot produce",
                action.id,
                shortcut
            );
        }
    }

    #[test]
    fn ctrl_and_the_platform_key_both_count_as_primary() {
        assert_eq!(
            shortcut_for(&keystroke("ctrl-k")),
            Some(Shortcut::primary("k"))
        );
        assert_eq!(
            shortcut_for(&keystroke("cmd-k")),
            Some(Shortcut::primary("k"))
        );
        assert_eq!(shortcut_for(&keystroke("k")), Some(Shortcut::plain("k")));
    }

    #[test]
    fn a_modifier_keeps_two_bindings_on_one_key_apart() {
        assert_eq!(resolved("alt-left"), Some(ActionId::NavBack));
        assert_eq!(resolved("left"), Some(ActionId::SeekBackward));
        assert_eq!(resolved("ctrl-f"), Some(ActionId::GoSearch));
        assert_eq!(resolved("f"), Some(ActionId::ToggleNowPlaying));
    }

    #[test]
    fn a_key_nothing_is_bound_to_resolves_to_nothing() {
        assert_eq!(resolved("z"), None);
        assert_eq!(resolved("ctrl-z"), None);
        // …but it is still a chord, which is what makes it bindable.
        assert_eq!(shortcut_for(&keystroke("z")), Some(Shortcut::plain("z")));
    }

    /// Any key, not only the ones the app shipped bindings for: the editor could not
    /// record Ctrl+J or F5 otherwise.
    #[test]
    fn a_key_the_app_ships_no_binding_for_is_still_a_chord() {
        assert_eq!(
            shortcut_for(&keystroke("ctrl-j")),
            Some(Shortcut::primary("j"))
        );
        assert_eq!(shortcut_for(&keystroke("f5")), Some(Shortcut::plain("f5")));
        assert_eq!(
            shortcut_for(&keystroke("ctrl-shift-home")),
            Some(Shortcut::new(
                Modifiers {
                    primary: true,
                    alt: false,
                    shift: true
                },
                app_actions::KeyName::new("home")
            ))
        );
    }

    /// The macOS/Windows/Linux resolution table, on a host that is only ever one of them.
    ///
    /// `secondary-` is how gpui spells "the platform's command modifier" and it resolves
    /// per OS (Cmd on macOS, Ctrl elsewhere — `Keystroke::parse_with_os`). Every one of
    /// those has to land on the *same* `Shortcut::primary`, or the registry's single
    /// shortcut table would need a macOS column and the keymap editor would record
    /// different chords on different machines.
    #[test]
    fn the_platform_command_modifier_resolves_to_one_chord_on_every_os() {
        use gpui::OperatingSystem;

        for os in [
            OperatingSystem::Mac,
            OperatingSystem::Windows,
            OperatingSystem::Linux,
        ] {
            for (spelling, expected) in [
                ("secondary-k", Shortcut::primary("k")),
                ("secondary-f", Shortcut::primary("f")),
                ("secondary-,", Shortcut::primary(",")),
                ("secondary-shift-p", {
                    let modifiers = Modifiers {
                        primary: true,
                        alt: false,
                        shift: true,
                    };
                    Shortcut::new(modifiers, app_actions::KeyName::new("p"))
                }),
                // Not a command chord at all: the same on every OS by construction.
                ("f11", Shortcut::plain("f11")),
                ("alt-left", {
                    let modifiers = Modifiers {
                        primary: false,
                        alt: true,
                        shift: false,
                    };
                    Shortcut::new(modifiers, app_actions::KeyName::new("left"))
                }),
            ] {
                let keystroke = Keystroke::parse_with_os(spelling, os)
                    .expect("gpui parses its own `secondary-` spelling");
                assert_eq!(
                    shortcut_for(&keystroke),
                    Some(expected),
                    "{spelling} resolves differently on {os:?}"
                );
            }
        }
    }

    /// And the OS-native spellings of the same key agree with it: ⌘K on a Mac, Ctrl+K on
    /// Windows and Linux are one binding, so the app ships one table.
    #[test]
    fn the_os_native_spellings_of_a_command_chord_agree() {
        use gpui::OperatingSystem;

        let mac = Keystroke::parse_with_os("cmd-k", OperatingSystem::Mac).unwrap();
        let windows = Keystroke::parse_with_os("ctrl-k", OperatingSystem::Windows).unwrap();
        let linux = Keystroke::parse_with_os("ctrl-k", OperatingSystem::Linux).unwrap();
        let expected = Some(Shortcut::primary("k"));

        assert_eq!(shortcut_for(&mac), expected);
        assert_eq!(shortcut_for(&windows), expected);
        assert_eq!(shortcut_for(&linux), expected);
    }

    /// The documented limit of the chord model, written down as a test so nobody "fixes"
    /// macOS fullscreen by adding `ctrl-cmd-f` to the registry and silently stealing
    /// Ctrl+F from search on Linux and Windows.
    #[test]
    fn ctrl_plus_cmd_cannot_be_told_apart_from_cmd_alone() {
        use gpui::OperatingSystem;

        let both = Keystroke::parse_with_os("ctrl-cmd-f", OperatingSystem::Mac).unwrap();
        assert_eq!(shortcut_for(&both), Some(Shortcut::primary("f")));
        assert_eq!(resolved("ctrl-f"), Some(ActionId::GoSearch));
    }

    /// Holding a modifier down is not a chord yet: the editor has to go on listening
    /// rather than record "Ctrl+Ctrl".
    #[test]
    fn a_modifier_on_its_own_is_not_a_chord() {
        assert_eq!(shortcut_for(&press("control")), None);
        assert_eq!(shortcut_for(&press("shift")), None);
        assert_eq!(shortcut_for(&press("")), None);
    }
}
