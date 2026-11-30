//! Resolving a keystroke against the action registry, so the app's shortcuts are
//! *listed* rather than written out once in a `match` and again in the help.

use app_actions::{Invocation, Modifiers, Shortcut, for_shortcut};
use gpui::{Context, Keystroke, Window};

use crate::app::AppShell;

impl AppShell {
    /// What a keystroke should run, or `None` for a key nothing is bound to.
    ///
    /// `typing` is "a text box has the focus", which is what makes the plain-letter
    /// shortcuts stand down ([`Shortcut::blocked_by_typing`]) while Ctrl+F and F11 still
    /// work mid-word.
    pub(crate) fn action_for_keystroke(
        &self,
        keystroke: &Keystroke,
        typing: bool,
    ) -> Option<Invocation> {
        let shortcut = shortcut_for(keystroke)?;
        if typing && shortcut.blocked_by_typing() {
            return None;
        }
        let action = for_shortcut(shortcut)?;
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

/// gpui's keystroke as a registry [`Shortcut`].
///
/// `primary` is Ctrl or the platform key (Cmd on macOS, Super elsewhere), so Ctrl+K and
/// Cmd+K both open the palette whichever desktop this runs on. `function` is not part of
/// a shortcut: F11 arrives as the key `"f11"` with no modifier, and a laptop that needs
/// Fn held to produce it must not look like a different binding.
///
/// The key is matched against the registry's `&'static str` keys rather than parsed, so
/// an unbound key (every letter the app does not use) costs one failed lookup.
fn shortcut_for(keystroke: &Keystroke) -> Option<Shortcut> {
    let modifiers = Modifiers {
        primary: keystroke.modifiers.control || keystroke.modifiers.platform,
        alt: keystroke.modifiers.alt,
        shift: keystroke.modifiers.shift,
    };
    let key = KEYS
        .iter()
        .copied()
        .find(|known| *known == keystroke.key.as_str())?;
    Some(Shortcut { modifiers, key })
}

/// Every key the registry's shortcuts use. Borrowing a `&'static str` out of this is
/// what lets a [`Shortcut`] stay `Copy` and comparable to the `const` ones in the
/// registry without allocating per keystroke.
const KEYS: &[&str] = &[
    "space", "n", "p", "l", "f", "q", "k", ",", "f11", "left", "right", "up", "down", "escape",
];

#[cfg(test)]
mod tests {
    use app_actions::{ActionId, shortcuts};

    use super::*;

    fn keystroke(text: &'static str) -> Keystroke {
        Keystroke::parse(text).expect("a keystroke the tests write themselves")
    }

    /// Every key the registry binds is one this translation knows, or that shortcut
    /// could never fire however the user pressed it.
    #[test]
    fn every_bound_key_can_be_recognised() {
        for (action, shortcut) in shortcuts() {
            assert!(
                KEYS.contains(&shortcut.key),
                "{:?} is bound to {:?}, which `shortcut_for` cannot produce",
                action.id,
                shortcut.key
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
        assert_eq!(
            shortcut_for(&keystroke("alt-left"))
                .and_then(for_shortcut)
                .map(|action| action.id),
            Some(ActionId::NavBack)
        );
        assert_eq!(
            shortcut_for(&keystroke("left"))
                .and_then(for_shortcut)
                .map(|action| action.id),
            Some(ActionId::SeekBackward)
        );
        assert_eq!(
            shortcut_for(&keystroke("ctrl-f"))
                .and_then(for_shortcut)
                .map(|action| action.id),
            Some(ActionId::GoSearch)
        );
        assert_eq!(
            shortcut_for(&keystroke("f"))
                .and_then(for_shortcut)
                .map(|action| action.id),
            Some(ActionId::ToggleNowPlaying)
        );
    }

    #[test]
    fn a_key_nothing_is_bound_to_resolves_to_nothing() {
        assert_eq!(shortcut_for(&keystroke("z")), None);
        assert_eq!(
            shortcut_for(&keystroke("ctrl-z"))
                .and_then(for_shortcut)
                .map(|action| action.id),
            None
        );
    }
}
