use app_core::Library;
use gpui::{Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::theme::Theme;

impl AppShell {
    pub(crate) fn render_collection(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let favorite_albums =
            pollster::block_on(self.library.favorite_albums()).unwrap_or_default();
        let favorite_tracks =
            pollster::block_on(self.library.favorite_tracks()).unwrap_or_default();

        let mut album_cards = Vec::new();
        for album in favorite_albums {
            album_cards.push(self.album_card(theme, album, cx));
        }

        let mut track_rows = Vec::new();
        for (index, track) in favorite_tracks.iter().enumerate() {
            track_rows.push(self.track_row(theme, track, favorite_tracks.clone(), index, cx));
        }

        div()
            .flex()
            .flex_col()
            .gap(theme.gap)
            .p(theme.padding)
            .child(div().text_color(theme.text).child("Favorite Albums"))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(theme.gap)
                    .children(album_cards),
            )
            .child(
                div()
                    .text_color(theme.text)
                    .mt(theme.gap)
                    .child("Favorite Tracks"),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme.gap_small)
                    .children(track_rows),
            )
    }
}
