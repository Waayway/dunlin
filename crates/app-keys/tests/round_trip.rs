//! The property the shortcut editor rests on: a chord written down and read back is the
//! same chord, in the canonical form the settings file holds *and* in the human form the
//! keyboard page draws — on either platform's spelling of the command modifier.
//!
//! Exhaustive over the eight modifier combinations crossed with every kind of key the
//! grammar allows (letters, digits, function keys, named keys, punctuation, and the two
//! characters that are also separators), rather than a handful of examples.

use app_keys::{KeyName, Modifiers, PrimaryName, Shortcut, chord};

/// One key of every kind the grammar allows.
const KEYS: [&str; 18] = [
    "a", "z", "k", "0", "9", "f1", "f11", "f24", "space", "enter", "escape", "tab", "left", "down",
    "pageup", ",", "+", "-",
];

fn every_modifier_set() -> Vec<Modifiers> {
    let mut sets = Vec::new();
    for primary in [false, true] {
        for alt in [false, true] {
            for shift in [false, true] {
                sets.push(Modifiers {
                    primary,
                    alt,
                    shift,
                });
            }
        }
    }
    sets
}

fn every_chord() -> Vec<Shortcut> {
    every_modifier_set()
        .into_iter()
        .flat_map(|modifiers| {
            KEYS.into_iter()
                .map(move |key| Shortcut::new(modifiers, KeyName::new(key)))
        })
        .collect()
}

#[test]
fn the_canonical_form_round_trips() {
    for chord in every_chord() {
        let text = chord::format(chord);
        assert_eq!(chord::parse(&text), Ok(chord), "{text}");
    }
}

#[test]
fn the_human_label_round_trips_on_both_platforms() {
    for chord in every_chord() {
        for primary in [PrimaryName::Ctrl, PrimaryName::Cmd] {
            let label = chord.label_with(primary);
            assert_eq!(chord::parse(&label), Ok(chord), "{label}");
        }
    }
}

/// The canonical form is also *canonical*: two spellings of one chord come back as one
/// text, so a file does not change behind the user's back and two entries cannot describe
/// the same chord differently.
#[test]
fn parsing_then_formatting_normalises_any_spelling() {
    for (text, canonical) in [
        ("Ctrl+K", "mod+k"),
        ("cmd-k", "mod+k"),
        ("SUPER K", "mod+k"),
        ("shift+alt+ctrl+K", "mod+alt+shift+k"),
        ("Alt+←", "alt+left"),
        ("Esc", "escape"),
        ("Ctrl++", "mod+plus"),
        ("ctrl+-", "mod+minus"),
        ("F11", "f11"),
        ("Return", "enter"),
    ] {
        let parsed = chord::parse(text).unwrap_or_else(|err| panic!("{text}: {err}"));
        assert_eq!(chord::format(parsed), canonical, "{text}");
        assert_eq!(chord::parse(canonical), Ok(parsed), "{text}");
    }
}

/// Two different chords never share a canonical text (and so never share a line in the
/// settings file).
#[test]
fn the_canonical_form_tells_every_chord_apart() {
    let chords = every_chord();
    let mut texts: Vec<String> = chords.iter().copied().map(chord::format).collect();
    texts.sort();
    texts.dedup();
    assert_eq!(texts.len(), chords.len());
}
