use app_settings::IMAGE_CACHE_MB_CHOICES;
use gpui::{Context, IntoElement};

use crate::app::AppShell;
use crate::settings_action::human_bytes;
use crate::theme::Theme;

use super::controls::{button, radio_group, radio_row};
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
                button(
                    theme,
                    "clear-image-cache",
                    "Clear cache",
                    cx.listener(|shell, _event, _window, cx| {
                        shell.clear_image_cache(cx);
                    }),
                ),
            ),
            setting_row(
                theme,
                "Clear the play history",
                Some(
                    "Everything this computer has recorded listening to. Nothing is \
                     removed from your TIDAL account."
                        .into(),
                ),
                button(
                    theme,
                    "clear-play-history",
                    "Clear history…",
                    // The same confirmation the history page's own button opens — one
                    // dialog, one `confirm_clear_history`, two ways in.
                    cx.listener(|shell, _event, _window, cx| {
                        shell.ask_clear_history(cx);
                    }),
                ),
            ),
        ];
        section(theme, "Storage", rows)
    }
}
