use std::collections::BTreeMap;

use app_keys::{Shortcut, chord};
use serde::{Deserialize, Deserializer, Serialize};

/// The keyboard shortcuts the user has changed, and **only** those.
///
/// One entry per action they actually moved — keyed by the action's stable string id
/// (`"playback.play_pause"`), valued with the chord, or `null` for an action they cleared
/// on purpose. The default map is never written down: a later version that changes a
/// default has to reach everyone who did not deliberately move that particular shortcut,
/// and a file holding all thirty-odd defaults would freeze whatever they were on the day
/// it was written.
///
/// Why the ids are plain strings here rather than `app_actions::ActionId`: the action
/// registry reads the settings (for the theme, the sort fields, the crossfade), so the
/// settings cannot read the registry. `app_actions::Keymap` is where an id becomes an
/// action; this type's job is to hold what the file says and to be strict about nothing
/// except the shape.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct ShortcutOverrides(BTreeMap<String, Option<Shortcut>>);

impl ShortcutOverrides {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Every override, in id order: what `app_actions::Keymap::from_stored` reads.
    pub fn entries(&self) -> impl Iterator<Item = (&str, Option<Shortcut>)> + '_ {
        self.0.iter().map(|(id, chord)| (id.as_str(), *chord))
    }

    /// Drops entries no action could ever have: an empty id. A *valid-looking* id this
    /// build does not know is kept, because a file written by a newer version must
    /// survive being loaded here (`app_actions::Keymap` ignores it).
    pub fn sanitize(&mut self) {
        self.0.retain(|id, _| !id.trim().is_empty());
    }
}

impl<'a> FromIterator<(&'a str, Option<Shortcut>)> for ShortcutOverrides {
    fn from_iter<I: IntoIterator<Item = (&'a str, Option<Shortcut>)>>(entries: I) -> Self {
        Self(
            entries
                .into_iter()
                .map(|(id, chord)| (id.to_string(), chord))
                .collect(),
        )
    }
}

impl<'de> Deserialize<'de> for ShortcutOverrides {
    /// Reads the chords as text and **drops** any it cannot parse, rather than failing.
    ///
    /// That is the whole reason this is hand-written: a hand-edited `"ctrl+wibble"` must
    /// cost the user that one shortcut (which then falls back to its default), not the
    /// entire settings file — and a `Deserialize` derived through
    /// `app_keys::Shortcut` would reject the document and take every other setting with
    /// it.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = BTreeMap::<String, Option<String>>::deserialize(deserializer)?;
        let mut kept = BTreeMap::new();
        for (id, text) in raw {
            match text {
                // An action the user cleared: no chord at all, deliberately.
                None => {
                    kept.insert(id, None);
                }
                Some(text) => match chord::parse(&text) {
                    Ok(chord) => {
                        kept.insert(id, Some(chord));
                    }
                    Err(err) => tracing::warn!(
                        action = %id,
                        chord = %text,
                        %err,
                        "ignoring a shortcut that is not a key chord; the action keeps its default"
                    ),
                },
            }
        }
        Ok(Self(kept))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> ShortcutOverrides {
        serde_json::from_str(text).expect("the tests write their own documents")
    }

    #[test]
    fn a_chord_round_trips_as_its_canonical_text() {
        let overrides = ShortcutOverrides::from_iter([
            ("playback.play_pause", Some(Shortcut::primary("space"))),
            ("view.fullscreen", None),
        ]);
        let text = serde_json::to_string(&overrides).expect("serializable");
        assert_eq!(
            text,
            r#"{"playback.play_pause":"mod+space","view.fullscreen":null}"#
        );
        assert_eq!(parse(&text), overrides);
    }

    #[test]
    fn a_chord_is_read_in_any_spelling_and_kept_in_one() {
        let overrides = parse(r#"{"playback.next": "Ctrl+Shift+N", "nav.home": "alt-h"}"#);
        assert_eq!(
            serde_json::to_string(&overrides).unwrap(),
            r#"{"nav.home":"alt+h","playback.next":"mod+shift+n"}"#
        );
    }

    /// The point of the hand-written reader: one broken line costs one shortcut.
    #[test]
    fn a_chord_that_is_not_a_chord_costs_only_its_own_entry() {
        let overrides = parse(
            r#"{
                "playback.next": "ctrl+wibble",
                "playback.previous": "",
                "nav.home": "alt+h"
            }"#,
        );
        assert_eq!(overrides.len(), 1);
        assert_eq!(
            overrides.entries().collect::<Vec<_>>(),
            vec![("nav.home", Some(Shortcut::alt("h")))]
        );
    }

    #[test]
    fn an_action_this_build_does_not_know_is_kept_for_the_version_that_does() {
        let overrides = parse(r#"{"playback.teleport": "ctrl+t"}"#);
        assert_eq!(
            overrides.len(),
            1,
            "a newer version's action is not dropped"
        );
    }

    #[test]
    fn an_entry_no_action_could_have_is_dropped_on_load() {
        let mut overrides = parse(r#"{"": "ctrl+t", "   ": null, "nav.home": "alt+h"}"#);
        overrides.sanitize();
        assert_eq!(
            overrides.entries().map(|(id, _)| id).collect::<Vec<_>>(),
            vec!["nav.home"]
        );
    }

    #[test]
    fn nothing_overridden_is_an_empty_table() {
        let overrides = ShortcutOverrides::default();
        assert!(overrides.is_empty());
        assert_eq!(serde_json::to_string(&overrides).unwrap(), "{}");
        assert_eq!(parse("{}"), overrides);
    }
}
