use app_actions::{ActionId, Shortcut};

/// What the Keyboard section of the settings page is in the middle of.
///
/// Session state, all three of it: what is persisted is the keymap itself (in the
/// settings file, as the user's overrides), never "which row was waiting for a key".
#[derive(Debug, Default)]
pub(crate) struct KeyboardEditor {
    /// The action whose row is listening for the next keystroke, if any.
    pub(crate) recording: Option<ActionId>,
    /// A rebinding the user has been asked about, because another action holds the chord.
    /// Only ever set for a conflict that *can* be resolved by replacing: a chord the app
    /// itself owns is refused outright, with [`KeyboardEditor::notice`] saying why.
    pub(crate) pending: Option<PendingRebind>,
    /// The last thing the section has to say — "Escape closes a menu…", or which action
    /// lost a chord to a replacement. Cleared as soon as the user does anything else, so
    /// it never looks like it is about the row they are on now.
    pub(crate) notice: Option<String>,
}

/// A rebinding waiting on the user's explicit "Replace".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PendingRebind {
    /// The action the user is rebinding.
    pub(crate) id: ActionId,
    pub(crate) chord: Shortcut,
    /// The action that holds the chord today, and would be left unbound.
    pub(crate) holder: ActionId,
}

impl KeyboardEditor {
    pub(crate) fn is_recording(&self, id: ActionId) -> bool {
        self.recording == Some(id)
    }

    /// Everything half-done, forgotten: leaving the settings page, or running any other
    /// action, must not leave a row listening for keys the user meant for the app.
    pub(crate) fn reset(&mut self) {
        self.recording = None;
        self.pending = None;
        self.notice = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_editor_is_listening_for_nothing() {
        let editor = KeyboardEditor::default();
        assert_eq!(editor.recording, None);
        assert_eq!(editor.pending, None);
        assert!(editor.notice.is_none());
        assert!(!editor.is_recording(ActionId::PlayPause));
    }

    #[test]
    fn resetting_forgets_a_half_finished_rebinding() {
        let mut editor = KeyboardEditor {
            recording: Some(ActionId::Next),
            pending: Some(PendingRebind {
                id: ActionId::Next,
                chord: Shortcut::plain("space"),
                holder: ActionId::PlayPause,
            }),
            notice: Some("something".to_string()),
        };
        editor.reset();
        assert!(editor.recording.is_none());
        assert!(editor.pending.is_none());
        assert!(editor.notice.is_none());
    }
}
