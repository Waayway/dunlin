use app_core::{Album, AlbumRow, Catalog};
use gpui::{Context, IntoElement, SharedString, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::components::cover::gradient_cover;
use crate::nav::NavAction;
use crate::theme::Theme;

impl AppShell {
    pub(crate) fn render_home(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let rows = pollster::block_on(self.catalog.home()).unwrap_or_default();
        let mut row_elements = Vec::new();
        for row in rows {
            row_elements.push(self.album_row(theme, row, cx));
        }
        div()
            .flex()
            .flex_col()
            .gap(theme.gap)
            .p(theme.padding)
            .children(row_elements)
    }

    fn album_row(
        &mut self,
        theme: &Theme,
        row: AlbumRow,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut cards = Vec::new();
        for album in row.albums {
            cards.push(self.album_card(theme, album, cx));
        }
        div()
            .flex()
            .flex_col()
            .gap(theme.gap_small)
            .child(div().text_color(theme.text).child(row.title))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(theme.gap)
                    .children(cards),
            )
    }

    pub(crate) fn album_card(
        &mut self,
        theme: &Theme,
        album: Album,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = album.id.clone();
        div()
            .id(SharedString::from(format!("album-{}", album.id)))
            .flex()
            .flex_col()
            .w(theme.cover_size)
            .gap(theme.gap_small)
            .cursor_pointer()
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.navigate(NavAction::OpenAlbum(id.clone()), cx);
            }))
            .child(
                div()
                    .w(theme.cover_size)
                    .h(theme.cover_size)
                    .rounded(theme.radius)
                    .bg(gradient_cover(album.id.as_str())),
            )
            .child(div().text_color(theme.text).child(album.title))
            .child(div().text_color(theme.text_muted).child(album.artist_name))
    }
}
