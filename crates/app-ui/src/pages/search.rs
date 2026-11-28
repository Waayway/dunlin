use gpui::{AnyElement, Context, IntoElement, KeyDownEvent, Styled, Window, div, prelude::*};

use crate::app::AppShell;
use crate::components::status::{empty_line, loading_line, retry_block};
use crate::loadable::Loadable;
use crate::theme::Theme;

impl AppShell {
    pub(crate) fn render_search(
        &mut self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let input = self.search_input(theme, window, cx);

        let body: AnyElement = match self.search_results.clone() {
            Loadable::NotRequested => {
                empty_line(theme, "Type to search tracks, albums and artists.").into_any_element()
            }
            Loadable::Loading => loading_line(theme).into_any_element(),
            Loadable::Failed { message } => retry_block(
                theme,
                &message,
                "retry-search",
                cx.listener(|this, _, _, cx| this.trigger_search(cx)),
            )
            .into_any_element(),
            Loadable::Ready(results)
                if results.tracks.is_empty()
                    && results.albums.is_empty()
                    && results.artists.is_empty() =>
            {
                empty_line(theme, "No results.").into_any_element()
            }
            Loadable::Ready(results) => {
                let mut track_rows = Vec::new();
                for (index, track) in results.tracks.iter().enumerate() {
                    track_rows.push(self.track_row(
                        theme,
                        track,
                        results.tracks.clone(),
                        index,
                        app_core::PlayContext::Search,
                        cx,
                    ));
                }
                let mut album_cards = Vec::new();
                for album in results.albums {
                    album_cards.push(self.album_card(theme, album, cx));
                }
                let mut artist_cards = Vec::new();
                for artist in results.artists {
                    artist_cards.push(self.artist_card(theme, artist, cx));
                }

                div()
                    .flex()
                    .flex_col()
                    .gap(theme.gap)
                    .when(!track_rows.is_empty(), |column| {
                        column.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(theme.gap_small)
                                .children(track_rows),
                        )
                    })
                    .when(!album_cards.is_empty(), |column| {
                        column.child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap(theme.gap)
                                .children(album_cards),
                        )
                    })
                    .when(!artist_cards.is_empty(), |column| {
                        column.child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap(theme.gap)
                                .children(artist_cards),
                        )
                    })
                    .into_any_element()
            }
        };

        div()
            .flex()
            .flex_col()
            .gap(theme.gap)
            .p(theme.padding)
            .child(input)
            .child(body)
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
                this.handle_search_key(event, clipboard, cx);
                cx.stop_propagation();
                cx.notify();
            }))
            .child(display)
    }
}
