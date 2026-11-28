use app_settings::IMAGE_CACHE_MB_CHOICES;
use gpui::{Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::settings_action::human_bytes;
use crate::theme::Theme;

use super::controls::{radio_group, radio_row};
use super::{section, setting_row};

impl AppShell {
    pub(crate) fn settings_storage(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let limit_mb = self.settings.current().image_cache_mb;
        let usage = self.image_cache_usage();

        // A snapped slider rather than a free one: the sizes that matter are an order of
        // magnitude apart, and snapping keeps the control testable and keyboard-free.
        let mut sizes = Vec::new();
        for choice in IMAGE_CACHE_MB_CHOICES {
            sizes.push(radio_row(
                theme,
                format!("cache-{choice}"),
                if choice >= 1_000 {
                    format!("{:.0} GB", choice as f32 / 1000.0)
                } else {
                    format!("{choice} MB")
                },
                limit_mb == choice,
                cx.listener(move |shell, _event, _window, cx| {
                    // Lowering the limit evicts straight away (`DiskCache::set_max_bytes`),
                    // so the number below updates on the next repaint.
                    shell.edit_settings(|settings| settings.image_cache_mb = choice, cx);
                }),
            ));
        }

        let rows = vec![
            setting_row(
                theme,
                "Cover art cache",
                Some(
                    format!(
                        "Currently using {}. Lowering the limit frees the difference now.",
                        human_bytes(usage)
                    )
                    .into(),
                ),
                radio_group(theme, sizes),
            ),
            setting_row(
                theme,
                "Clear the cache",
                Some("Covers are fetched again the next time they are shown.".into()),
                div()
                    .id("clear-image-cache")
                    .px(theme.gap)
                    .py(theme.gap_small)
                    .rounded(theme.radius_small)
                    .cursor_pointer()
                    .bg(theme.surface_active)
                    .text_color(theme.text)
                    .hover(|row| row.bg(theme.surface_hover))
                    .on_click(cx.listener(|shell, _event, _window, cx| {
                        shell.clear_image_cache(cx);
                    }))
                    .child("Clear cache")
                    .into_any_element(),
            ),
            setting_row(
                theme,
                "Clear the play history",
                Some(
                    "Everything this computer has recorded listening to. Nothing is \
                     removed from your TIDAL account."
                        .into(),
                ),
                div()
                    .id("clear-play-history")
                    .px(theme.gap)
                    .py(theme.gap_small)
                    .rounded(theme.radius_small)
                    .cursor_pointer()
                    .bg(theme.surface_active)
                    .text_color(theme.text)
                    .hover(|row| row.bg(theme.surface_hover))
                    // The same confirmation the history page's own button opens — one
                    // dialog, one `confirm_clear_history`, two ways in.
                    .on_click(cx.listener(|shell, _event, _window, cx| {
                        shell.ask_clear_history(cx);
                    }))
                    .child("Clear history…")
                    .into_any_element(),
            ),
        ];
        section(theme, "Storage", rows)
    }
}
