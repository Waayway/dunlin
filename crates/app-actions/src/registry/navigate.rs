use crate::action::{AppAction, always};
use crate::action_arg::ArgumentKind::None as NoArg;
use crate::action_group::ActionGroup::Navigate;
use crate::action_id::ActionId;
use crate::shortcut::Shortcut;

/// Every page the sidebar (or a keystroke) can reach, plus the two history steps.
///
/// Opening a page is always available: a page that has nothing to show says so itself,
/// which is a better answer than a greyed-out row that cannot explain why.
pub(super) const ACTIONS: &[AppAction] = &[
    AppAction {
        id: ActionId::GoHome,
        label: "Home",
        group: Navigate,
        keywords: &["start", "recommended", "for you"],
        argument: NoArg,
        shortcut: None,
        enabled: always,
    },
    AppAction {
        id: ActionId::GoSearch,
        label: "Search",
        group: Navigate,
        keywords: &["find", "look up"],
        argument: NoArg,
        shortcut: Some(Shortcut::primary("f")),
        enabled: always,
    },
    AppAction {
        id: ActionId::GoCollection,
        label: "Collection",
        group: Navigate,
        keywords: &["favorites", "library", "saved"],
        argument: NoArg,
        shortcut: None,
        enabled: always,
    },
    AppAction {
        id: ActionId::GoQueue,
        label: "Queue",
        group: Navigate,
        keywords: &["up next", "playing next"],
        argument: NoArg,
        shortcut: Some(Shortcut::primary("q")),
        enabled: always,
    },
    AppAction {
        id: ActionId::GoLyrics,
        label: "Lyrics",
        group: Navigate,
        keywords: &["words", "text", "sing"],
        argument: NoArg,
        shortcut: Some(Shortcut::plain("l")),
        enabled: always,
    },
    AppAction {
        id: ActionId::GoHistory,
        label: "History",
        group: Navigate,
        keywords: &["recently played", "past"],
        argument: NoArg,
        shortcut: None,
        enabled: always,
    },
    AppAction {
        id: ActionId::GoActivity,
        label: "My activity",
        group: Navigate,
        keywords: &["top artists", "top tracks", "stats", "month"],
        argument: NoArg,
        shortcut: None,
        enabled: always,
    },
    AppAction {
        id: ActionId::GoSettings,
        label: "Settings",
        group: Navigate,
        keywords: &["preferences", "options", "configure"],
        argument: NoArg,
        shortcut: Some(Shortcut::primary(",")),
        enabled: always,
    },
    AppAction {
        id: ActionId::NavBack,
        label: "Back",
        group: Navigate,
        keywords: &["previous page", "return"],
        argument: NoArg,
        shortcut: Some(Shortcut::alt("left")),
        enabled: |context| context.can_go_back,
    },
    AppAction {
        id: ActionId::NavForward,
        label: "Forward",
        group: Navigate,
        keywords: &["next page"],
        argument: NoArg,
        shortcut: Some(Shortcut::alt("right")),
        enabled: |context| context.can_go_forward,
    },
];
