use std::collections::BTreeSet;

use app_catalog::TrackListKind;

use super::{all, find, for_shortcut, shortcuts};
use crate::action_id::ActionId;
use crate::context::ActionContext;
use crate::shortcut::Shortcut;

/// The registry covers the id list exactly: an action added to [`ActionId`] without an
/// entry (or the other way round) fails here instead of silently vanishing from every
/// menu in the app.
#[test]
fn every_id_has_exactly_one_entry() {
    let ids: Vec<ActionId> = all().map(|action| action.id).collect();
    let unique: BTreeSet<ActionId> = ids.iter().copied().collect();
    assert_eq!(unique.len(), ids.len(), "an id has two registry entries");
    assert_eq!(
        unique,
        ActionId::ALL.into_iter().collect::<BTreeSet<_>>(),
        "the registry and ActionId::ALL have drifted apart"
    );
}

#[test]
fn every_action_is_labelled_and_its_keywords_are_searchable() {
    for action in all() {
        assert!(!action.label.is_empty(), "{:?} has no label", action.id);
        assert!(
            !action.label.ends_with('…') && !action.label.ends_with("..."),
            "{:?} should not trail off: {}",
            action.id,
            action.label
        );
        assert_eq!(
            action.group,
            find(action.id).expect("registered").group,
            "{:?} is listed under two groups",
            action.id
        );
        for keyword in action.keywords {
            assert!(!keyword.is_empty(), "{:?} has an empty keyword", action.id);
            assert_eq!(
                *keyword,
                keyword.to_lowercase(),
                "{:?}'s keywords are matched case-insensitively, so keep them lower case",
                action.id
            );
        }
    }
}

/// Two actions on one key combination would make the keyboard's behaviour depend on
/// registry order. (Phase 7k's editor detects the same clash for a user's own map.)
#[test]
fn no_two_actions_share_a_shortcut() {
    let mut seen = BTreeSet::new();
    for (action, shortcut) in shortcuts() {
        assert!(
            seen.insert(shortcut.label()),
            "{:?} repeats {}",
            action.id,
            shortcut.label()
        );
    }
    assert!(seen.len() >= 14, "the app's existing shortcuts are missing");
}

/// The shortcuts `app-ui` handled by hand before the registry existed, as a list: if one
/// of them loses its binding, a user's muscle memory breaks silently.
#[test]
fn the_shortcuts_the_app_already_had_are_all_still_bound() {
    let bound = |id: ActionId| find(id).and_then(|action| action.shortcut);
    assert_eq!(bound(ActionId::PlayPause), Some(Shortcut::plain("space")));
    assert_eq!(bound(ActionId::Next), Some(Shortcut::plain("n")));
    assert_eq!(bound(ActionId::Previous), Some(Shortcut::plain("p")));
    assert_eq!(bound(ActionId::GoLyrics), Some(Shortcut::plain("l")));
    assert_eq!(
        bound(ActionId::ToggleNowPlaying),
        Some(Shortcut::plain("f"))
    );
    assert_eq!(
        bound(ActionId::ToggleFullscreen),
        Some(Shortcut::plain("f11"))
    );
    assert_eq!(bound(ActionId::SeekForward), Some(Shortcut::plain("right")));
    assert_eq!(bound(ActionId::SeekBackward), Some(Shortcut::plain("left")));
    assert_eq!(bound(ActionId::GoSearch), Some(Shortcut::primary("f")));
    assert_eq!(bound(ActionId::GoQueue), Some(Shortcut::primary("q")));
    assert_eq!(bound(ActionId::GoSettings), Some(Shortcut::primary(",")));
    assert_eq!(bound(ActionId::NavBack), Some(Shortcut::alt("left")));
    assert_eq!(bound(ActionId::NavForward), Some(Shortcut::alt("right")));
    assert_eq!(
        bound(ActionId::OpenCommandPalette),
        Some(Shortcut::primary("k"))
    );
}

#[test]
fn a_keystroke_finds_the_action_it_runs() {
    assert_eq!(
        for_shortcut(Shortcut::primary("k")).map(|action| action.id),
        Some(ActionId::OpenCommandPalette)
    );
    // The pair that must not be confused: Alt+← navigates, a bare ← seeks.
    assert_eq!(
        for_shortcut(Shortcut::alt("left")).map(|action| action.id),
        Some(ActionId::NavBack)
    );
    assert_eq!(
        for_shortcut(Shortcut::plain("left")).map(|action| action.id),
        Some(ActionId::SeekBackward)
    );
    assert_eq!(
        for_shortcut(Shortcut::primary("z")).map(|action| action.id),
        None
    );
}

#[test]
fn nothing_is_offered_to_a_signed_out_user() {
    let signed_out = ActionContext {
        logged_in: false,
        ..ActionContext::default()
    };
    assert!(!all().any(|action| action.is_enabled(&signed_out)));
    let signed_in = ActionContext::default();
    assert!(all().any(|action| action.is_enabled(&signed_in)));
}

#[test]
fn transport_actions_wait_for_something_to_be_loaded() {
    let idle = ActionContext::default();
    for id in [
        ActionId::PlayPause,
        ActionId::Next,
        ActionId::Previous,
        ActionId::SeekForward,
        ActionId::SeekBackward,
        ActionId::SetSpeed,
    ] {
        let action = find(id).expect("registered");
        assert!(!action.is_enabled(&idle), "{id:?} with nothing playing");
    }

    // With a queue playing, everything but the page-dependent three is available.
    let playing = ActionContext {
        has_track: true,
        queue_len: 4,
        ..ActionContext::default()
    };
    for action in all() {
        if matches!(
            action.id,
            ActionId::NavBack | ActionId::NavForward | ActionId::SortTrackList
        ) {
            continue;
        }
        assert!(
            action.is_enabled(&playing),
            "{:?} should be available while something plays",
            action.id
        );
    }
}

#[test]
fn navigation_follows_the_history_and_sorting_follows_the_page() {
    let nowhere = ActionContext::default();
    let enabled =
        |id: ActionId, context: &ActionContext| find(id).expect("registered").is_enabled(context);
    assert!(!enabled(ActionId::NavBack, &nowhere));
    assert!(!enabled(ActionId::NavForward, &nowhere));
    assert!(!enabled(ActionId::SortTrackList, &nowhere));

    let deep = ActionContext {
        can_go_back: true,
        sort_list: Some(TrackListKind::Album),
        ..ActionContext::default()
    };
    assert!(enabled(ActionId::NavBack, &deep));
    assert!(!enabled(ActionId::NavForward, &deep));
    assert!(enabled(ActionId::SortTrackList, &deep));
}

/// A station needs a seed, and a reshuffle needs something to reorder.
#[test]
fn the_queue_length_gates_radio_and_reshuffle() {
    let enabled =
        |id: ActionId, context: &ActionContext| find(id).expect("registered").is_enabled(context);
    let empty = ActionContext::default();
    assert!(!enabled(ActionId::StartRadio, &empty));
    assert!(!enabled(ActionId::Reshuffle, &empty));

    let one = ActionContext {
        has_track: true,
        queue_len: 1,
        ..ActionContext::default()
    };
    assert!(enabled(ActionId::StartRadio, &one), "one track still seeds");
    assert!(
        !enabled(ActionId::Reshuffle, &one),
        "one track has no other order"
    );
}
