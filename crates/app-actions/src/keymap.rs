use std::collections::BTreeMap;

use app_keys::Shortcut;

use crate::action_id::ActionId;
use crate::conflict::Conflict;
use crate::registry;
use crate::reserved;

/// The registry's default bindings with the user's own rebindings over the top.
///
/// It holds **only the overrides** — one entry per action the user has actually changed,
/// `None` for one they unbound — and never a copy of the default map. That is what lets
/// a later version change a default and have the change reach everyone who has not
/// deliberately moved that particular shortcut, and it is the shape the settings file
/// stores ([`Keymap::stored`]).
///
/// One type answers both directions: [`Keymap::shortcut`] for "which key runs this
/// action" (the keyboard page, the palette's hints) and [`Keymap::action_for`] for "what
/// does this key run" (the shell's `on_key_down`). Nothing else may answer either, or the
/// two would drift.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Keymap {
    overrides: BTreeMap<ActionId, Option<Shortcut>>,
}

impl Keymap {
    /// The defaults, with nothing overridden: a fresh install's keyboard.
    pub fn defaults() -> Self {
        Self::default()
    }

    /// The map a settings file describes. Entries naming an action this build does not
    /// know are dropped (the file may have been written by a newer version), which is the
    /// same rule [`ActionId::from_name`] states.
    pub fn from_stored<'a>(stored: impl IntoIterator<Item = (&'a str, Option<Shortcut>)>) -> Self {
        let mut overrides = BTreeMap::new();
        for (name, chord) in stored {
            if let Some(id) = ActionId::from_name(name) {
                overrides.insert(id, chord);
            }
        }
        Self { overrides }
    }

    /// The overrides, as a settings file writes them: the action's stable string id and
    /// the chord, or `None` for an action the user unbound. In id order, so the file does
    /// not churn between saves.
    pub fn stored(&self) -> impl Iterator<Item = (&'static str, Option<Shortcut>)> + '_ {
        self.overrides
            .iter()
            .map(|(id, chord)| (id.as_str(), *chord))
    }

    /// What runs this action today: the user's chord if they set one, the registry's
    /// default otherwise, `None` if the action has no binding at all (either because it
    /// ships without one or because the user cleared it).
    pub fn shortcut(&self, id: ActionId) -> Option<Shortcut> {
        match self.overrides.get(&id) {
            Some(chord) => *chord,
            None => Self::default_shortcut(id),
        }
    }

    /// What the registry ships for this action, whatever the user has done since.
    pub fn default_shortcut(id: ActionId) -> Option<Shortcut> {
        registry::find(id).and_then(|action| action.shortcut)
    }

    /// Whether the user has moved this action's binding away from the default.
    pub fn is_custom(&self, id: ActionId) -> bool {
        self.overrides.contains_key(&id)
    }

    pub fn is_empty(&self) -> bool {
        self.overrides.is_empty()
    }

    /// Which action a chord runs, reading the effective map — so an action whose default
    /// the user moved elsewhere no longer answers to it.
    pub fn action_for(&self, chord: Shortcut) -> Option<ActionId> {
        registry::all()
            .map(|action| action.id)
            .find(|id| self.shortcut(*id) == Some(chord))
    }

    /// What stands in the way of binding `chord` to `id`: a chord the app or a text box
    /// owns, or another action already holding it. `None` means the rebinding is free to
    /// happen — including when `chord` is what `id` already runs.
    pub fn conflict(&self, chord: Shortcut, id: ActionId) -> Option<Conflict> {
        if let Some(held) = reserved::find(chord) {
            return Some(Conflict::Reserved(held));
        }
        match self.action_for(chord) {
            Some(other) if other != id => Some(Conflict::Action(other)),
            _ => None,
        }
    }

    /// Binds `chord` to `id`, leaving every other action alone — so this is only correct
    /// once [`Keymap::conflict`] says nothing is in the way (or the user has chosen to
    /// replace, which is [`Keymap::rebind_replacing`]).
    ///
    /// A chord that *is* the default drops the override instead of writing it down: the
    /// stored map stays the set of real differences, and the action goes on following any
    /// future change to that default.
    pub fn rebind(&mut self, id: ActionId, chord: Shortcut) {
        if Self::default_shortcut(id) == Some(chord) {
            self.overrides.remove(&id);
        } else {
            self.overrides.insert(id, Some(chord));
        }
    }

    /// Binds `chord` to `id` and clears it from whichever action held it — what the
    /// keyboard page's explicit "Replace" does, and the only way a chord moves off an
    /// action the user did not name.
    ///
    /// Returns the action that lost it, if any. A reserved chord is refused: it belongs
    /// to the app rather than to an action, so there is nothing to take it from.
    pub fn rebind_replacing(&mut self, id: ActionId, chord: Shortcut) -> Option<ActionId> {
        if reserved::find(chord).is_some() {
            return None;
        }
        let displaced = self.action_for(chord).filter(|other| *other != id);
        if let Some(other) = displaced {
            self.unbind(other);
        }
        self.rebind(id, chord);
        displaced
    }

    /// Leaves the action with no binding at all, which is a choice the file records: an
    /// action the user cleared must not pick its default back up on the next release.
    pub fn unbind(&mut self, id: ActionId) {
        self.overrides.insert(id, None);
    }

    /// Forgets the user's choice for one action: back to the registry's default.
    pub fn reset(&mut self, id: ActionId) {
        self.overrides.remove(&id);
    }

    /// Forgets every choice: the keyboard of a fresh install.
    pub fn reset_all(&mut self) {
        self.overrides.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_keymap_is_the_registrys_own_list() {
        let keys = Keymap::defaults();
        assert!(keys.is_empty());
        assert_eq!(
            keys.shortcut(ActionId::PlayPause),
            Some(Shortcut::plain("space"))
        );
        assert_eq!(
            keys.action_for(Shortcut::plain("space")),
            Some(ActionId::PlayPause)
        );
        assert_eq!(keys.shortcut(ActionId::VolumeUp), None, "ships unbound");
        assert!(!keys.is_custom(ActionId::PlayPause));
    }

    #[test]
    fn a_rebinding_moves_the_key_and_leaves_the_old_one_dead() {
        let mut keys = Keymap::defaults();
        keys.rebind(ActionId::PlayPause, Shortcut::primary("p"));
        assert_eq!(
            keys.shortcut(ActionId::PlayPause),
            Some(Shortcut::primary("p"))
        );
        assert_eq!(
            keys.action_for(Shortcut::primary("p")),
            Some(ActionId::PlayPause)
        );
        assert_eq!(
            keys.action_for(Shortcut::plain("space")),
            None,
            "the default must stop firing once it has been moved"
        );
        assert!(keys.is_custom(ActionId::PlayPause));
    }

    /// Only the differences are stored, so a later version changing a default still
    /// reaches a user who never touched that shortcut.
    #[test]
    fn only_the_users_own_choices_are_stored() {
        let mut keys = Keymap::defaults();
        keys.rebind(ActionId::Next, Shortcut::primary("n"));
        keys.unbind(ActionId::ToggleFullscreen);
        let stored: Vec<(&str, Option<String>)> = keys
            .stored()
            .map(|(name, chord)| (name, chord.map(|chord| chord.to_chord())))
            .collect();
        assert_eq!(
            stored,
            vec![
                ("playback.next", Some("mod+n".to_string())),
                ("view.fullscreen", None),
            ]
        );
    }

    #[test]
    fn rebinding_an_action_to_its_own_default_stores_nothing() {
        let mut keys = Keymap::defaults();
        keys.rebind(ActionId::Next, Shortcut::primary("n"));
        keys.rebind(ActionId::Next, Shortcut::plain("n"));
        assert!(
            keys.is_empty(),
            "back on the default, with nothing recorded"
        );
        assert_eq!(keys.shortcut(ActionId::Next), Some(Shortcut::plain("n")));
    }

    #[test]
    fn an_unbound_action_stays_unbound_and_says_so() {
        let mut keys = Keymap::defaults();
        keys.unbind(ActionId::PlayPause);
        assert_eq!(keys.shortcut(ActionId::PlayPause), None);
        assert_eq!(keys.action_for(Shortcut::plain("space")), None);
        assert!(keys.is_custom(ActionId::PlayPause));
        keys.reset(ActionId::PlayPause);
        assert_eq!(
            keys.shortcut(ActionId::PlayPause),
            Some(Shortcut::plain("space"))
        );
        assert!(!keys.is_custom(ActionId::PlayPause));
    }

    #[test]
    fn resetting_everything_restores_the_whole_default_map() {
        let mut keys = Keymap::defaults();
        keys.rebind(ActionId::PlayPause, Shortcut::primary("p"));
        keys.unbind(ActionId::GoSearch);
        keys.reset_all();
        assert_eq!(keys, Keymap::defaults());
        for id in ActionId::ALL {
            assert_eq!(keys.shortcut(id), Keymap::default_shortcut(id), "{id:?}");
        }
    }

    #[test]
    fn a_chord_another_action_holds_is_a_conflict_naming_it() {
        let keys = Keymap::defaults();
        assert_eq!(
            keys.conflict(Shortcut::plain("space"), ActionId::Next),
            Some(Conflict::Action(ActionId::PlayPause))
        );
        assert_eq!(
            keys.conflict(Shortcut::plain("space"), ActionId::PlayPause),
            None,
            "the chord an action already runs is not a conflict with itself"
        );
        assert_eq!(keys.conflict(Shortcut::primary("j"), ActionId::Next), None);
    }

    #[test]
    fn a_chord_the_app_owns_is_a_conflict_nothing_can_replace() {
        let mut keys = Keymap::defaults();
        let escape = Shortcut::plain("escape");
        assert!(matches!(
            keys.conflict(escape, ActionId::Next),
            Some(Conflict::Reserved(_))
        ));
        assert_eq!(keys.rebind_replacing(ActionId::Next, escape), None);
        assert_eq!(
            keys.shortcut(ActionId::Next),
            Some(Shortcut::plain("n")),
            "a refused rebinding changes nothing"
        );
    }

    #[test]
    fn replacing_takes_the_chord_off_the_action_that_held_it() {
        let mut keys = Keymap::defaults();
        let space = Shortcut::plain("space");
        assert_eq!(
            keys.rebind_replacing(ActionId::Next, space),
            Some(ActionId::PlayPause)
        );
        assert_eq!(keys.shortcut(ActionId::Next), Some(space));
        assert_eq!(
            keys.shortcut(ActionId::PlayPause),
            None,
            "the action that lost the chord is unbound, not left on a dead default"
        );
        assert_eq!(keys.action_for(space), Some(ActionId::Next));
    }

    /// Two actions can never both answer to one chord, whatever the user does: that is
    /// what makes `action_for` a function rather than a guess.
    #[test]
    fn no_chord_ever_runs_two_actions() {
        let mut keys = Keymap::defaults();
        keys.rebind_replacing(ActionId::Next, Shortcut::plain("space"));
        keys.rebind_replacing(ActionId::GoHome, Shortcut::primary("f"));
        let mut bound: Vec<String> = ActionId::ALL
            .into_iter()
            .filter_map(|id| keys.shortcut(id))
            .map(|chord| chord.to_chord())
            .collect();
        let count = bound.len();
        bound.sort();
        bound.dedup();
        assert_eq!(bound.len(), count);
    }

    /// The default map is complete in the sense that matters: every action is on the
    /// keyboard page, and the ones that ship with no chord are a list someone wrote down
    /// on purpose. Adding an action without a default now shows up here rather than
    /// silently becoming the twenty-first unreachable row.
    #[test]
    fn every_action_either_ships_with_a_chord_or_is_deliberately_unbound() {
        for id in ActionId::ALL {
            assert!(registry::find(id).is_some(), "{id:?} has no registry entry");
        }
        let unbound: Vec<&str> = ActionId::ALL
            .into_iter()
            .filter(|id| Keymap::default_shortcut(*id).is_none())
            .map(ActionId::as_str)
            .collect();
        assert_eq!(
            unbound,
            vec![
                "playback.volume_up",
                "playback.volume_down",
                "playback.mute",
                "playback.shuffle",
                "playback.shuffle_cycle",
                "playback.reshuffle",
                "playback.repeat",
                "playback.repeat_cycle",
                "playback.speed",
                "playback.sleep_timer",
                "playback.crossfade",
                "playback.radio",
                "nav.home",
                "nav.collection",
                "nav.history",
                "nav.activity",
                "library.sort",
                "settings.ai_tracks",
                "settings.equalizer_preset",
                "settings.theme",
            ],
            "the actions that ship unbound are a deliberate list, not an accident"
        );
        assert_eq!(
            ActionId::ALL.len() - unbound.len(),
            registry::shortcuts().count(),
            "every bound action is one of the registry's own pairs"
        );
    }

    #[test]
    fn a_stored_map_from_a_newer_version_keeps_what_this_build_understands() {
        let keys = Keymap::from_stored([
            ("playback.next", Some(Shortcut::primary("n"))),
            ("playback.teleport", Some(Shortcut::primary("t"))),
            ("view.fullscreen", None),
        ]);
        assert_eq!(
            keys.shortcut(ActionId::Next),
            Some(Shortcut::primary("n")),
            "a known action is rebound"
        );
        assert_eq!(keys.shortcut(ActionId::ToggleFullscreen), None);
        assert_eq!(
            keys.stored().count(),
            2,
            "the action this build has never heard of is dropped, not kept"
        );
    }

    /// The round trip the settings file depends on.
    #[test]
    fn a_keymap_survives_being_written_down_and_read_back() {
        let mut keys = Keymap::defaults();
        keys.rebind(ActionId::PlayPause, Shortcut::primary("space"));
        keys.unbind(ActionId::GoLyrics);
        keys.rebind(ActionId::VolumeUp, Shortcut::alt("up"));
        let written: Vec<(String, Option<Shortcut>)> = keys
            .stored()
            .map(|(name, chord)| (name.to_string(), chord))
            .collect();
        let read_back =
            Keymap::from_stored(written.iter().map(|(name, chord)| (name.as_str(), *chord)));
        assert_eq!(read_back, keys);
    }
}
