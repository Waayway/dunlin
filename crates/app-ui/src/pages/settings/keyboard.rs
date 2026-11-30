use app_actions::{ActionGroup, AppAction, Keymap};
use gpui::{AnyElement, Context, IntoElement, SharedString, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::theme::Theme;

use super::controls::button;
use super::{section, setting_row};

impl AppShell {
    /// "Keyboard": every action the registry knows, the key that runs it today, and the
    /// three things the user can do about it — record a new chord, clear it, or put it
    /// back. Desktop only, like the shortcuts themselves.
    ///
    /// One row per *action*, not per palette row: a chord runs an action, and "Theme" is
    /// one binding rather than one per theme.
    pub(crate) fn settings_keyboard(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let keys = self.keymap();
        let changed = !keys.is_empty();
        let mut rows = vec![setting_row(
            theme,
            "Shortcuts",
            Some(
                "Pick \"Change\" and press the keys you want. Shortcuts with no modifier \
                 (a bare letter, Space, an arrow) stand down while you are typing in a \
                 text box, so they never swallow a search. Only what you change is saved."
                    .into(),
            ),
            button(
                theme,
                "shortcuts-reset-all",
                if changed {
                    "Reset all to defaults"
                } else {
                    "Everything is at its default"
                },
                cx.listener(move |shell, _event, _window, cx| {
                    if changed {
                        shell.reset_all_shortcuts(cx);
                    }
                }),
            ),
        )];

        if let Some(notice) = self.keyboard.notice.clone() {
            rows.push(
                div()
                    .py(theme.gap_small)
                    .text_color(theme.danger)
                    .child(notice)
                    .into_any_element(),
            );
        }

        let mut group = None;
        for action in app_actions::all() {
            if group != Some(action.group) {
                group = Some(action.group);
                rows.push(group_heading(theme, action.group));
            }
            rows.push(self.shortcut_row(theme, action, &keys, cx));
        }
        section(theme, "Keyboard", rows)
    }

    /// One action: its name, the chord in force, and the buttons that change it.
    fn shortcut_row(
        &self,
        theme: &Theme,
        action: &'static AppAction,
        keys: &Keymap,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = action.id;
        let recording = self.keyboard.is_recording(id);
        let chord = keys.shortcut(id);
        let custom = keys.is_custom(id);
        let mut controls: Vec<AnyElement> = Vec::new();
        if recording {
            controls.push(button(
                theme,
                format!("shortcut-cancel-{}", id.as_str()),
                "Cancel",
                cx.listener(|shell, _event, _window, cx| shell.cancel_recording(cx)),
            ));
        } else {
            controls.push(button(
                theme,
                format!("shortcut-change-{}", id.as_str()),
                "Change",
                cx.listener(move |shell, _event, _window, cx| shell.record_shortcut(id, cx)),
            ));
            if chord.is_some() {
                controls.push(button(
                    theme,
                    format!("shortcut-clear-{}", id.as_str()),
                    "Clear",
                    cx.listener(move |shell, _event, _window, cx| shell.clear_shortcut(id, cx)),
                ));
            }
            if custom {
                controls.push(button(
                    theme,
                    format!("shortcut-reset-{}", id.as_str()),
                    "Reset",
                    cx.listener(move |shell, _event, _window, cx| shell.reset_shortcut(id, cx)),
                ));
            }
        }

        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap_small)
            .py(theme.gap_small)
            .child(
                div()
                    .flex_1()
                    .min_w(gpui::px(0.0))
                    .text_color(theme.text)
                    .child(action.label),
            )
            .child(chord_cap(
                theme,
                recording,
                chord.map(|chord| chord.label()),
            ))
            .children(controls)
            .into_any_element()
    }
}

/// A small heading between the groups, so thirty-four rows read as four lists.
fn group_heading(theme: &Theme, group: ActionGroup) -> AnyElement {
    div()
        .pt(theme.gap)
        .text_color(theme.text_muted)
        .child(group.label())
        .into_any_element()
}

/// The key cap: the chord, "Press the keys…" while the row is listening, or "Not set".
fn chord_cap(theme: &Theme, recording: bool, label: Option<String>) -> AnyElement {
    let (text, muted): (SharedString, bool) = match (recording, label) {
        (true, _) => ("Press the keys…".into(), false),
        (false, Some(label)) => (label.into(), false),
        (false, None) => ("Not set".into(), true),
    };
    div()
        .flex_none()
        .w(theme.shortcut_chord_width)
        .px(theme.gap_small)
        .py(theme.gap_small)
        .rounded(theme.radius_small)
        .border_1()
        .border_color(if recording {
            theme.accent
        } else {
            theme.border
        })
        .bg(if recording {
            theme.surface_active
        } else {
            theme.surface
        })
        .text_color(if muted { theme.text_muted } else { theme.text })
        .child(text)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use app_actions::ActionId;

    /// The page lists every action exactly once — the whole registry, not the subset
    /// that happens to have a default binding.
    #[test]
    fn every_action_gets_a_row() {
        let listed: Vec<ActionId> = app_actions::all().map(|action| action.id).collect();
        assert_eq!(listed.len(), ActionId::ALL.len());
        for id in ActionId::ALL {
            assert!(listed.contains(&id), "{id:?} has no row");
        }
    }

    /// The action id the row's four element ids are built from has to be unique, or two
    /// rows would share a gpui element id and one would swallow the other's clicks.
    #[test]
    fn each_rows_buttons_have_an_id_of_their_own() {
        let mut ids: Vec<&str> = ActionId::ALL.into_iter().map(ActionId::as_str).collect();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count);
    }
}
