use crate::action::{AppAction, always};
use crate::action_arg::ArgumentKind::{self, None as NoArg};
use crate::action_group::ActionGroup::Settings;
use crate::action_id::ActionId;

/// The settings a user changes often enough to want them a keystroke away, rather than
/// the whole settings page: the sort of the list in front of them, the AI filter, the
/// equalizer preset and the theme.
pub(super) const ACTIONS: &[AppAction] = &[
    AppAction {
        id: ActionId::SortTrackList,
        label: "Sort this list",
        group: Settings,
        keywords: &["order", "arrange", "by title", "by artist"],
        argument: ArgumentKind::Sort,
        shortcut: None,
        // Only a page that actually shows a sortable track list has a list to sort.
        enabled: |context| context.sort_list.is_some(),
    },
    AppAction {
        id: ActionId::ToggleAiTracks,
        label: "Allow or hide AI-generated tracks",
        group: Settings,
        keywords: &["ai", "filter", "generated"],
        argument: NoArg,
        shortcut: None,
        enabled: always,
    },
    AppAction {
        id: ActionId::SetEqualizerPreset,
        label: "Equalizer preset",
        group: Settings,
        keywords: &["eq", "bass", "vocal", "rock", "flat", "tone"],
        argument: ArgumentKind::EqualizerPreset,
        shortcut: None,
        enabled: always,
    },
    AppAction {
        id: ActionId::SetTheme,
        label: "Theme",
        group: Settings,
        keywords: &["dark", "light", "appearance", "colours"],
        argument: ArgumentKind::Theme,
        shortcut: None,
        enabled: always,
    },
];
