use app_settings::ThemeChoice;
use gpui::{Context, IntoElement};

use crate::app::AppShell;
use crate::theme::Theme;

use super::controls::{radio_group, radio_row};
use super::{section, setting_row};

impl AppShell {
    pub(crate) fn settings_appearance(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let current = self.settings.current().theme;
        let mut choices = Vec::new();
        for choice in ThemeChoice::ALL {
            choices.push(radio_row(
                theme,
                format!("theme-{choice:?}"),
                choice.label(),
                current == choice,
                cx.listener(move |shell, _event, _window, cx| {
                    // `apply_settings` sets the `Theme` global, so the whole shell —
                    // including this page — repaints in the new palette immediately.
                    shell.edit_settings(|settings| settings.theme = choice, cx);
                }),
            ));
        }
        section(
            theme,
            "Appearance",
            vec![setting_row(
                theme,
                "Theme",
                Some("Follow the system, or pin one palette.".into()),
                radio_group(theme, choices),
            )],
        )
    }
}
