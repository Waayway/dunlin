use crate::action_arg::ArgumentKind;
use crate::action_group::ActionGroup;
use crate::action_id::ActionId;
use crate::context::ActionContext;
use crate::invocation::Invocation;
use crate::registry;
use app_keys::Shortcut;

/// One runnable row: an action, or one choice of an action that takes an argument.
///
/// The registry holds 34 actions; a menu shows rather more rows than that, because
/// "Theme" is three rows and "Playback speed" is six. Expanding that is this type's whole
/// job, so every shell gets the same rows and the same labels.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionEntry {
    pub invocation: Invocation,
    /// What the row says: the action's label, or `"Theme: Dark"` for a choice.
    pub label: String,
    pub group: ActionGroup,
    pub keywords: &'static [&'static str],
    /// The shortcut hint as the user's own keymap has it, on the row that runs the action
    /// with no argument — a choice row never shows one, because the binding runs the
    /// action, not that choice.
    pub shortcut: Option<Shortcut>,
    /// Whether this is the choice already in force (a tick in the row).
    pub checked: bool,
    /// Whether it can be run right now. Rows that cannot are still listed, greyed out:
    /// "why is Back not available" is a better answer than a row that is not there.
    pub enabled: bool,
}

impl ActionEntry {
    pub fn id(&self) -> ActionId {
        self.invocation.id
    }
}

/// Every row, in registry order: the actions that take no argument as themselves, the
/// ones that do as one row per choice.
pub fn entries(context: &ActionContext) -> Vec<ActionEntry> {
    let mut rows = Vec::new();
    for action in registry::all() {
        let enabled = action.is_enabled(context);
        if action.argument == ArgumentKind::None {
            rows.push(ActionEntry {
                invocation: Invocation::new(action.id),
                label: action.label.to_string(),
                group: action.group,
                keywords: action.keywords,
                // The user's chord, not the registry's default: the palette shows what
                // actually works today (`ActionContext::keys`).
                shortcut: context.keys.shortcut(action.id),
                checked: false,
                enabled,
            });
            continue;
        }
        for choice in action.argument.choices(context) {
            rows.push(ActionEntry {
                invocation: Invocation::with(action.id, choice.arg),
                label: format!("{}: {}", action.label, choice.label),
                group: action.group,
                keywords: action.keywords,
                shortcut: None,
                checked: choice.checked,
                enabled,
            });
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use app_catalog::TrackListKind;
    use app_core::{PlaybackSpeed, ShuffleMode};
    use app_settings::ThemeChoice;

    use super::*;
    use crate::action_arg::ActionArg;

    fn labels(context: &ActionContext) -> Vec<String> {
        entries(context).into_iter().map(|row| row.label).collect()
    }

    #[test]
    fn an_action_with_no_argument_is_one_row_with_its_own_label() {
        let rows = entries(&ActionContext::default());
        let play = rows
            .iter()
            .find(|row| row.id() == ActionId::PlayPause)
            .expect("listed");
        assert_eq!(play.label, "Play or pause");
        assert_eq!(play.invocation.arg, ActionArg::None);
        assert_eq!(play.shortcut.map(|key| key.label()), Some("Space".into()));
        assert_eq!(
            rows.iter()
                .filter(|row| row.id() == ActionId::PlayPause)
                .count(),
            1
        );
    }

    /// What the brief calls "the palette shows the user's chord": the hint on a row is
    /// whatever the keymap says today, not the registry's default.
    #[test]
    fn a_rebound_action_shows_the_users_own_chord() {
        let mut keys = crate::Keymap::defaults();
        keys.rebind(ActionId::PlayPause, app_keys::Shortcut::primary("space"));
        keys.unbind(ActionId::GoLyrics);
        let rows = entries(&ActionContext {
            keys,
            ..ActionContext::default()
        });
        let hint = |id: ActionId| {
            rows.iter()
                .find(|row| row.id() == id)
                .and_then(|row| row.shortcut)
                .map(|chord| chord.label())
        };
        assert_eq!(
            hint(ActionId::PlayPause),
            Some(app_keys::Shortcut::primary("space").label().to_string())
        );
        assert_eq!(hint(ActionId::GoLyrics), None, "a cleared chord shows none");
        assert!(
            hint(ActionId::GoQueue).is_some(),
            "an action the user left alone keeps its default hint"
        );
    }

    #[test]
    fn an_action_with_choices_becomes_one_row_per_choice() {
        let labels = labels(&ActionContext::default());
        assert!(labels.contains(&"Theme: Dark".to_string()), "{labels:?}");
        assert!(labels.contains(&"Theme: Light".to_string()));
        assert!(labels.contains(&"Shuffle: Album runs".to_string()));
        assert!(labels.contains(&"Playback speed: 1.5x".to_string()));
        assert!(labels.contains(&"Sleep timer: 30 minutes".to_string()));
        assert!(
            labels.contains(&"Crossfade: 6 s".to_string())
                || labels.iter().any(|label| label.starts_with("Crossfade: "))
        );
        assert!(labels.contains(&"Equalizer preset: Rock".to_string()));
    }

    /// A choice row carries no shortcut hint: `Space` plays, it does not pick a theme.
    #[test]
    fn choice_rows_show_no_shortcut() {
        for row in entries(&ActionContext::default()) {
            if row.invocation.arg != ActionArg::None {
                assert_eq!(row.shortcut, None, "{} should show no hint", row.label);
            }
        }
    }

    #[test]
    fn the_row_in_force_is_ticked() {
        let context = ActionContext {
            theme: ThemeChoice::Dark,
            shuffle: ShuffleMode::Tracks,
            speed: PlaybackSpeed::NORMAL,
            ..ActionContext::default()
        };
        let ticked: Vec<String> = entries(&context)
            .into_iter()
            .filter(|row| row.checked)
            .map(|row| row.label)
            .collect();
        assert!(ticked.contains(&"Theme: Dark".to_string()), "{ticked:?}");
        assert!(ticked.contains(&"Shuffle: On, track by track".to_string()));
        assert!(ticked.contains(&"Playback speed: 1x".to_string()));
    }

    /// Nothing is dropped for being unavailable, and nothing claims to be available when
    /// its action is not: the rows of a disabled action are disabled rows.
    #[test]
    fn unavailable_rows_are_listed_but_not_enabled() {
        let speed: Vec<ActionEntry> = entries(&ActionContext::default())
            .into_iter()
            .filter(|row| row.id() == ActionId::SetSpeed)
            .collect();
        assert_eq!(speed.len(), PlaybackSpeed::PRESETS.len());
        assert!(speed.iter().all(|row| !row.enabled));
    }

    /// "Sort this list" has no choices at all off a sortable page, so it contributes no
    /// rows rather than one dead row.
    #[test]
    fn an_action_whose_choices_depend_on_the_page_only_appears_with_them() {
        let nowhere = labels(&ActionContext::default());
        assert!(
            !nowhere
                .iter()
                .any(|label| label.starts_with("Sort this list")),
            "{nowhere:?}"
        );

        let on_an_album = labels(&ActionContext {
            sort_list: Some(TrackListKind::Album),
            ..ActionContext::default()
        });
        assert!(on_an_album.contains(&"Sort this list: Title".to_string()));
        assert!(
            on_an_album.contains(&"Sort this list: Album order".to_string())
                || on_an_album
                    .iter()
                    .any(|label| label.starts_with("Sort this list: "))
        );
    }

    #[test]
    fn every_row_is_labelled_and_keeps_its_group() {
        for row in entries(&ActionContext {
            sort_list: Some(TrackListKind::Favorites),
            ..ActionContext::default()
        }) {
            assert!(!row.label.is_empty());
            let action = registry::find(row.id()).expect("registered");
            assert_eq!(row.group, action.group);
            assert_eq!(row.keywords, action.keywords);
        }
    }
}
