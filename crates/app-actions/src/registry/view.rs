use crate::action::{AppAction, always};
use crate::action_arg::ArgumentKind::None as NoArg;
use crate::action_group::ActionGroup::View;
use crate::action_id::ActionId;
use crate::shortcut::Shortcut;

/// What the window itself does: the Now Playing overlay, real OS fullscreen, and the
/// palette that lists all of this.
pub(super) const ACTIONS: &[AppAction] = &[
    AppAction {
        id: ActionId::ToggleNowPlaying,
        label: "Toggle Now Playing",
        group: View,
        keywords: &["full view", "cover", "expand"],
        argument: NoArg,
        shortcut: Some(Shortcut::plain("f")),
        enabled: always,
    },
    AppAction {
        id: ActionId::ToggleFullscreen,
        label: "Toggle fullscreen",
        group: View,
        keywords: &["maximise", "window"],
        argument: NoArg,
        shortcut: Some(Shortcut::plain("f11")),
        enabled: always,
    },
    AppAction {
        id: ActionId::OpenCommandPalette,
        label: "Command palette",
        group: View,
        keywords: &["commands", "actions", "run"],
        argument: NoArg,
        shortcut: Some(Shortcut::primary("k")),
        enabled: always,
    },
];
