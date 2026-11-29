use app_settings::NowPlayingTab;
use gpui::component::tab::{Tab, TabBar};
use gpui::{Context, IntoElement, Styled, Window, div, prelude::*, px};

use crate::app::AppShell;
use crate::theme::Theme;

impl AppShell {
    /// The right-hand panel: a "Lyrics" | "Queue" tab strip over whichever tab's
    /// content, persisted in `Settings::now_playing_tab`.
    ///
    /// Lyrics reuses `render_lyrics` (3c) verbatim — same synced highlight, auto-scroll
    /// and click-to-seek, nothing re-implemented — and Queue reuses the queue page's own
    /// `queue_contents` (extracted in this phase so there is one queue body, not a copy).
    pub(crate) fn now_playing_right(
        &mut self,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let active = self.settings.current().now_playing_tab;
        let selected_index = match active {
            NowPlayingTab::Lyrics => 0,
            NowPlayingTab::Queue => 1,
        };

        let shell = cx.weak_entity();
        let tabs = TabBar::new("now-playing-tabs")
            .pill()
            .selected_index(selected_index)
            .on_click(move |index, _window, app| {
                let tab = if *index == 0 {
                    NowPlayingTab::Lyrics
                } else {
                    NowPlayingTab::Queue
                };
                let _ = shell.update(app, |shell, cx| {
                    shell.edit_settings(|settings| settings.now_playing_tab = tab, cx);
                });
            })
            .child(Tab::new().label("Lyrics"))
            .child(Tab::new().label("Queue"));

        let body = match active {
            NowPlayingTab::Lyrics => self.render_lyrics(theme, window, cx).into_any_element(),
            NowPlayingTab::Queue => self.queue_contents(theme, window, cx),
        };

        div()
            .id("now-playing-panel")
            .min_w(theme.field_width)
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .gap(theme.gap)
            .child(tabs)
            .child(div().flex_1().min_h(px(0.0)).child(body))
    }
}
