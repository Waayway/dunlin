use std::collections::HashMap;

use crate::favorite_message::FavoriteKind;

/// The favorite changes the user has asked for and TIDAL has not confirmed yet, keyed by
/// kind and id text.
///
/// Every heart reads this before the loaded id set (`FavoriteIds`), which is what makes a
/// click visible *immediately and in every state*: before this, a click was only drawn
/// when `favorite_ids` was `Loadable::Ready`, so clicking a heart while the id set was
/// still loading — or after its load had failed — changed nothing on screen whether the
/// call succeeded or not.
///
/// An entry lives from the click until the call comes back: on success the loaded set is
/// updated (or reloaded) to agree with it, on failure dropping the entry *is* the
/// rollback.
#[derive(Debug, Default)]
pub(crate) struct PendingFavorites {
    intents: HashMap<(FavoriteKind, String), bool>,
}

impl PendingFavorites {
    pub(crate) fn set(&mut self, kind: FavoriteKind, id: &str, favorite: bool) {
        self.intents.insert((kind, id.to_string()), favorite);
    }

    pub(crate) fn clear(&mut self, kind: FavoriteKind, id: &str) {
        self.intents.remove(&(kind, id.to_string()));
    }

    /// Dropped wholesale when a fresh id set lands: that set is TIDAL's own answer and
    /// outranks every heart still waiting for a confirmation.
    pub(crate) fn clear_all(&mut self) {
        self.intents.clear();
    }

    pub(crate) fn state(&self, kind: FavoriteKind, id: &str) -> Option<bool> {
        self.intents.get(&(kind, id.to_string())).copied()
    }

    /// Only the tests ask: "is the rollback complete?" is not a question the UI has.
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.intents.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_id_has_no_intent() {
        let pending = PendingFavorites::default();
        assert_eq!(pending.state(FavoriteKind::Track, "t1"), None);
        assert!(pending.is_empty());
    }

    #[test]
    fn an_intent_is_read_back_per_kind() {
        let mut pending = PendingFavorites::default();
        pending.set(FavoriteKind::Track, "same-id", true);
        assert_eq!(pending.state(FavoriteKind::Track, "same-id"), Some(true));
        assert_eq!(pending.state(FavoriteKind::Album, "same-id"), None);
    }

    #[test]
    fn clearing_one_intent_leaves_the_others() {
        let mut pending = PendingFavorites::default();
        pending.set(FavoriteKind::Track, "t1", true);
        pending.set(FavoriteKind::Track, "t2", false);
        pending.clear(FavoriteKind::Track, "t1");
        assert_eq!(pending.state(FavoriteKind::Track, "t1"), None);
        assert_eq!(pending.state(FavoriteKind::Track, "t2"), Some(false));
    }

    #[test]
    fn the_newest_intent_for_an_id_wins() {
        let mut pending = PendingFavorites::default();
        pending.set(FavoriteKind::Track, "t1", true);
        pending.set(FavoriteKind::Track, "t1", false);
        assert_eq!(pending.state(FavoriteKind::Track, "t1"), Some(false));
    }

    #[test]
    fn a_landed_id_set_clears_every_intent() {
        let mut pending = PendingFavorites::default();
        pending.set(FavoriteKind::Track, "t1", true);
        pending.set(FavoriteKind::Playlist, "p1", false);
        pending.clear_all();
        assert!(pending.is_empty());
    }
}
