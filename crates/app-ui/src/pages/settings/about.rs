use gpui::{AnyElement, ClipboardItem, Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::brand::{APP_NAME, LICENSE_LINE, NOT_AFFILIATED, REPOSITORY_URL, VERSION};
use crate::theme::Theme;

use super::section;

impl AppShell {
    pub(crate) fn settings_about(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let rows: Vec<AnyElement> = vec![
            div()
                .text_color(theme.text)
                .child(format!("{APP_NAME} {VERSION}"))
                .into_any_element(),
            // Required by the project's own rule: no TIDAL branding, and say plainly
            // that this is not TIDAL's software.
            div()
                .text_color(theme.text_muted)
                .child(NOT_AFFILIATED)
                .into_any_element(),
            div()
                .text_color(theme.text_muted)
                .child(LICENSE_LINE)
                .into_any_element(),
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme.gap_small)
                .child(div().text_color(theme.text_muted).child(REPOSITORY_URL))
                .child(
                    // No browser is opened from here: `tidal-api` owns the one
                    // `BrowserOpener` the app has, and the settings page has no business
                    // reaching for it. Copying the link is the honest action.
                    div()
                        .id("copy-repository-url")
                        .px(theme.gap_small)
                        .py(theme.gap_small)
                        .rounded(theme.radius_small)
                        .cursor_pointer()
                        .bg(theme.surface_active)
                        .text_color(theme.text)
                        .hover(|row| row.bg(theme.surface_hover))
                        .on_click(cx.listener(|_shell, _event, _window, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(
                                REPOSITORY_URL.to_string(),
                            ));
                        }))
                        .child("Copy link"),
                )
                .into_any_element(),
        ];
        section(theme, "About", rows)
    }
}
