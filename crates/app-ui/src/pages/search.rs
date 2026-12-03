use gpui::component::input::Input;
use gpui::{AnyElement, Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::components::status::{empty_line, loading_line, retry_block};
use crate::loadable::Loadable;
use crate::theme::Theme;

impl AppShell {
    pub(crate) fn render_search(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        // The kit's `Input`/`InputState`: it owns the caret, the selection and the
        // clipboard, and `ShellInputs` already wired its `Change` to the debounced
        // search.
        let input = Input::new(&self.inputs.search);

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
                        "Search results".to_string(),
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
            .p(theme.page_padding)
            .child(input)
            .child(body)
    }
}
