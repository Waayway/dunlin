use app_core::{Album, Artist, HomeItem, HomeSection, Playlist};
use gpui::{AnyElement, Context, IntoElement, SharedString, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::components::badges::explicit_badge;
use crate::components::cover::gradient_cover;
use crate::nav::NavAction;
use crate::theme::Theme;

impl AppShell {
    pub(crate) fn render_home(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let sections = pollster::block_on(self.services.catalog.home()).unwrap_or_default();
        let mut section_elements = Vec::new();
        for section in sections {
            section_elements.push(self.home_section(theme, section, cx));
        }
        div()
            .flex()
            .flex_col()
            .gap(theme.gap)
            .p(theme.padding)
            .children(section_elements)
    }

    fn home_section(
        &mut self,
        theme: &Theme,
        section: HomeSection,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut cards = Vec::new();
        for item in section.items {
            cards.push(self.home_item_card(theme, item, cx));
        }
        div()
            .flex()
            .flex_col()
            .gap(theme.gap_small)
            .child(div().text_color(theme.text).child(section.title))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(theme.gap)
                    .children(cards),
            )
    }

    fn home_item_card(
        &mut self,
        theme: &Theme,
        item: HomeItem,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match item {
            HomeItem::Album(album) => self.album_card(theme, album, cx).into_any_element(),
            HomeItem::Playlist(playlist) => self.playlist_card(theme, playlist).into_any_element(),
            HomeItem::Artist(artist) => self.artist_card(theme, artist).into_any_element(),
        }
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
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme.gap_small)
                    .child(div().text_color(theme.text).child(album.title))
                    .when(album.explicit, |row| row.child(explicit_badge(theme))),
            )
            .child(div().text_color(theme.text_muted).child(album.artist_name))
    }

    /// Playlist and artist pages are the next slice: these home cards show the item but
    /// are not clickable yet.
    fn playlist_card(&mut self, theme: &Theme, playlist: Playlist) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_col()
            .w(theme.cover_size)
            .gap(theme.gap_small)
            .child(
                div()
                    .w(theme.cover_size)
                    .h(theme.cover_size)
                    .rounded(theme.radius)
                    .bg(gradient_cover(playlist.id.as_str())),
            )
            .child(div().text_color(theme.text).child(playlist.name))
            .child(
                div()
                    .text_color(theme.text_muted)
                    .child(format!("{} tracks", playlist.track_count)),
            )
    }

    fn artist_card(&mut self, theme: &Theme, artist: Artist) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_col()
            .w(theme.cover_size)
            .gap(theme.gap_small)
            .child(
                div()
                    .w(theme.cover_size)
                    .h(theme.cover_size)
                    .rounded(theme.radius)
                    .bg(gradient_cover(artist.id.as_str())),
            )
            .child(div().text_color(theme.text).child(artist.name))
    }
}
