//! Rebinding a shortcut: recording a chord, deciding what a conflict means, and writing
//! the result into the settings.
//!
//! The rules themselves are not here — `app_actions::Keymap` owns which key runs what,
//! what collides with what and what may be replaced. This file is the shell's half: the
//! keystroke the user just pressed, the one state machine the page draws, and one call to
//! `edit_settings`.

use app_actions::{ActionId, Conflict, Keymap, Shortcut};
use app_settings::ShortcutOverrides;
use gpui::{Context, Keystroke};

use crate::app::AppShell;
use crate::keyboard_state::PendingRebind;
use crate::shortcuts::shortcut_for;

impl AppShell {
    /// The keyboard as it is today: the registry's defaults with the user's own
    /// rebindings over the top. Built from the settings on demand rather than cached, for
    /// the same reason `action_context` is: the settings hub is the single source of
    /// truth, and a cached copy is one more thing to invalidate.
    pub(crate) fn keymap(&self) -> Keymap {
        Keymap::from_stored(self.settings.current().shortcuts.entries())
    }

    /// Starts listening for the chord that should run `id`.
    pub(crate) fn record_shortcut(&mut self, id: ActionId, cx: &mut Context<Self>) {
        self.keyboard.reset();
        self.keyboard.recording = Some(id);
        cx.notify();
    }

    pub(crate) fn cancel_recording(&mut self, cx: &mut Context<Self>) {
        self.keyboard.reset();
        cx.notify();
    }

    /// Takes the keystroke the recording row was waiting for.
    ///
    /// Returns whether the keystroke was consumed — it always is while a row is
    /// listening, because a key pressed at a "press the keys you want" prompt must never
    /// also run the action it is currently bound to.
    pub(crate) fn take_recorded_keystroke(
        &mut self,
        keystroke: &Keystroke,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(id) = self.keyboard.recording else {
            return false;
        };
        // A modifier on its own ("ctrl", "shift") is not a chord: the user is still
        // holding the combination down. Keep listening rather than refusing it.
        let Some(chord) = shortcut_for(keystroke) else {
            return true;
        };
        // Escape leaves the prompt. It is a reserved chord anyway, so this costs the user
        // nothing they could otherwise have had.
        if chord == Shortcut::plain("escape") {
            self.cancel_recording(cx);
            return true;
        }
        self.keyboard.recording = None;
        self.apply_recorded_chord(id, chord, cx);
        true
    }

    /// What a recorded chord means: taken by the app (refuse, and say why), taken by
    /// another action (ask), or free (bind it).
    fn apply_recorded_chord(&mut self, id: ActionId, chord: Shortcut, cx: &mut Context<Self>) {
        let mut keys = self.keymap();
        match keys.conflict(chord, id) {
            Some(Conflict::Reserved(held)) => {
                self.keyboard.notice =
                    Some(format!("{} cannot be rebound. {}", chord, held.reason));
                cx.notify();
            }
            Some(Conflict::Action(holder)) => {
                self.keyboard.pending = Some(PendingRebind { id, chord, holder });
                cx.notify();
            }
            None => {
                keys.rebind(id, chord);
                self.store_keymap(keys, cx);
            }
        }
    }

    /// The user's explicit "Replace": the chord moves, and the action that held it is
    /// left with none — which is the only honest outcome, since the alternative (giving
    /// it the default of the action it is replacing, say) would be a second rebinding
    /// nobody asked for.
    pub(crate) fn confirm_pending_rebind(&mut self, cx: &mut Context<Self>) {
        let Some(pending) = self.keyboard.pending.take() else {
            return;
        };
        let mut keys = self.keymap();
        let displaced = keys.rebind_replacing(pending.id, pending.chord);
        self.store_keymap(keys, cx);
        self.keyboard.notice = displaced
            .and_then(app_actions::find)
            .map(|action| format!("{} now has no shortcut.", action.label));
        cx.notify();
    }

    pub(crate) fn dismiss_pending_rebind(&mut self, cx: &mut Context<Self>) {
        self.keyboard.pending = None;
        cx.notify();
    }

    /// Leaves an action with no shortcut at all, and records that choice: it must not
    /// come back on the next release.
    pub(crate) fn clear_shortcut(&mut self, id: ActionId, cx: &mut Context<Self>) {
        self.keyboard.reset();
        let mut keys = self.keymap();
        keys.unbind(id);
        self.store_keymap(keys, cx);
    }

    /// Back to the registry's default for one action. The default may be held by whatever
    /// the user moved it to, so this goes through the same conflict question a fresh
    /// recording does rather than quietly creating two owners of one chord.
    pub(crate) fn reset_shortcut(&mut self, id: ActionId, cx: &mut Context<Self>) {
        self.keyboard.reset();
        match Keymap::default_shortcut(id) {
            Some(chord) => self.apply_recorded_chord(id, chord, cx),
            None => {
                let mut keys = self.keymap();
                keys.reset(id);
                self.store_keymap(keys, cx);
            }
        }
    }

    /// Back to the keyboard of a fresh install, in one step.
    pub(crate) fn reset_all_shortcuts(&mut self, cx: &mut Context<Self>) {
        self.keyboard.reset();
        let mut keys = self.keymap();
        keys.reset_all();
        self.store_keymap(keys, cx);
    }

    /// The one write: the keymap's overrides into the settings, through the same
    /// `edit_settings` every other control on the page uses (so the hub broadcasts, the
    /// page repaints and one debounced save lands).
    fn store_keymap(&mut self, keys: Keymap, cx: &mut Context<Self>) {
        let overrides = ShortcutOverrides::from_iter(keys.stored());
        self.edit_settings(move |settings| settings.shortcuts = overrides, cx);
    }
}
