//! Ranking over the real registry: what a user typing in the command palette sees.
//!
//! The unit tests in `fuzzy.rs` pin the scoring rules down on made-up strings; these
//! pin down the answers for the list the app actually ships, which is the thing a
//! change to the scoring would quietly break.

use app_actions::{ActionContext, ActionId, Candidate, Invocation, entries, rank};
use app_catalog::TrackListKind;

/// The context the palette is usually opened in: something playing, a playlist page
/// behind it, somewhere to go back to.
fn busy_context() -> ActionContext {
    ActionContext {
        has_track: true,
        queue_len: 12,
        can_go_back: true,
        sort_list: Some(TrackListKind::Playlist),
        ..ActionContext::default()
    }
}

/// The rows a query produces, best first, as labels.
fn matches(query: &str) -> Vec<String> {
    let rows = entries(&busy_context());
    let candidates: Vec<Candidate<'_>> = rows
        .iter()
        .map(|row| Candidate::with_keywords(&row.label, row.keywords))
        .collect();
    rank(query, &candidates)
        .into_iter()
        .map(|hit| rows[hit.index].label.clone())
        .collect()
}

/// The invocations a query produces, best first.
fn invocations(query: &str) -> Vec<Invocation> {
    let rows = entries(&busy_context());
    let candidates: Vec<Candidate<'_>> = rows
        .iter()
        .map(|row| Candidate::with_keywords(&row.label, row.keywords))
        .collect();
    rank(query, &candidates)
        .into_iter()
        .map(|hit| rows[hit.index].invocation)
        .collect()
}

#[test]
fn an_empty_query_lists_every_row_in_registry_order() {
    let all = matches("");
    assert_eq!(all.len(), entries(&busy_context()).len());
    assert_eq!(all.first().map(String::as_str), Some("Play or pause"));
}

#[test]
fn typing_a_label_puts_that_action_first() {
    for (query, expected) in [
        ("play", "Play or pause"),
        ("next", "Next track"),
        ("sleep", "Sleep timer: Off"),
        ("crossfade", "Crossfade: Off"),
        ("queue", "Queue"),
        ("settings", "Settings"),
        ("command", "Command palette"),
        ("fullscreen", "Toggle fullscreen"),
    ] {
        let hits = matches(query);
        assert_eq!(
            hits.first().map(String::as_str),
            Some(expected),
            "{query:?} ranked {hits:?}"
        );
    }
}

/// Half a word is enough, and so are the initials of a two-word label.
#[test]
fn a_prefix_or_the_initials_are_enough() {
    assert_eq!(
        matches("nex").first().map(String::as_str),
        Some("Next track")
    );
    assert_eq!(
        matches("np").first().map(String::as_str),
        Some("Toggle Now Playing")
    );
}

/// A choice reached by typing its own name, not only the action's.
#[test]
fn an_argument_choice_is_findable_by_its_own_name() {
    assert_eq!(
        invocations("dark").first().map(|hit| hit.id),
        Some(ActionId::SetTheme)
    );
    assert_eq!(
        matches("album runs").first().map(String::as_str),
        Some("Shuffle: Album runs")
    );
    assert_eq!(
        matches("1.5").first().map(String::as_str),
        Some("Playback speed: 1.5x")
    );
}

/// A synonym nobody would guess is the label finds the row anyway.
#[test]
fn keywords_find_a_row_the_user_cannot_name() {
    assert_eq!(
        invocations("skip").first().map(|hit| hit.id),
        Some(ActionId::Next)
    );
    assert_eq!(
        invocations("preferences").first().map(|hit| hit.id),
        Some(ActionId::GoSettings)
    );
    assert_eq!(
        invocations("station").first().map(|hit| hit.id),
        Some(ActionId::StartRadio)
    );
}

#[test]
fn nothing_matches_a_query_that_is_in_no_label_or_keyword() {
    assert!(matches("qzxj").is_empty());
}

/// The palette's rows are a pure function of the query and the context: the same two
/// give the same list, every time.
#[test]
fn the_same_query_always_gives_the_same_list() {
    assert_eq!(matches("sh"), matches("sh"));
    assert_eq!(matches("e"), matches("e"));
}

/// Rows the context disables are still listed (greyed out by the palette), so a query
/// that names one finds it and can say why it is unavailable.
#[test]
fn a_disabled_row_is_still_found() {
    let rows = entries(&ActionContext::default());
    let candidates: Vec<Candidate<'_>> = rows
        .iter()
        .map(|row| Candidate::with_keywords(&row.label, row.keywords))
        .collect();
    let hits = rank("play", &candidates);
    let best = &rows[hits[0].index];
    assert_eq!(best.id(), ActionId::PlayPause);
    assert!(!best.enabled, "nothing is loaded, so it cannot run");
}
