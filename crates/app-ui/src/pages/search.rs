use gpui::{Context, IntoElement, KeyDownEvent, Styled, Window, div, prelude::*};

use crate::app::AppShell;
use crate::theme::Theme;

impl AppShell {
    pub(crate) fn render_search(
        &mut self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let results = self.search_results.clone();
        let input = self.search_input(theme, window, cx);

        let mut track_rows = Vec::new();
        for (index, track) in results.tracks.iter().enumerate() {
            track_rows.push(self.track_row(theme, track, results.tracks.clone(), index, cx));
        }

        let album_rows = results.albums.into_iter().map(|album| {
            div()
                .text_color(theme.text)
                .child(format!("Album: {} — {}", album.title, album.artist_name))
        });
        let artist_rows = results.artists.into_iter().map(|artist| {
            div()
                .text_color(theme.text)
                .child(format!("Artist: {}", artist.name))
        });

        div()
            .flex()
            .flex_col()
            .gap(theme.gap)
            .p(theme.padding)
            .child(input)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme.gap_small)
                    .children(track_rows)
                    .children(album_rows)
                    .children(artist_rows),
            )
    }

    fn search_input(
        &mut self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let has_query = !self.search_query.is_empty();
        let display = if has_query {
            format!("{}▏", self.search_query)
        } else {
            "Search tracks, albums, artists…".to_string()
        };
        let focused = self.search_focus.is_focused(window);
        div()
            .id("search-input")
            .track_focus(&self.search_focus)
            .w_full()
            .px(theme.gap)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .bg(theme.surface)
            .border_1()
            .border_color(if focused {
                theme.border_focus
            } else {
                theme.border
            })
            .text_color(if has_query {
                theme.text
            } else {
                theme.text_muted
            })
            .on_click(cx.listener(|this, _event, window, cx| {
                this.search_focus.focus(window, cx);
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                let clipboard = crate::paste::is_paste(&event.keystroke)
                    .then(|| cx.read_from_clipboard().and_then(|item| item.text()))
                    .flatten();
                this.handle_search_key(event, clipboard);
                cx.stop_propagation();
                cx.notify();
            }))
            .child(display)
    }
}
