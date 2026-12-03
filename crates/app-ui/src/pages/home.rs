use app_core::{Album, Artist, HomeItem, HomeSection, Playlist};
use gpui::{AnyElement, Context, IntoElement, SharedString, Styled, div, prelude::*, px};

use crate::app::AppShell;
use crate::components::badges::{ai_badge, explicit_badge};
use crate::components::status::{empty_line, loading_line, retry_block};
use crate::loadable::Loadable;
use crate::nav::NavAction;
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

impl AppShell {
    pub(crate) fn render_home(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        if matches!(self.home, Loadable::NotRequested) {
            self.home = Loadable::Loading;
            let catalog = self.services.catalog.clone();
            self.load(cx, async move { catalog.home().await }, |shell, loaded| {
                shell.home = loaded;
            });
        }

        let body: AnyElement = match self.home.clone() {
            Loadable::NotRequested | Loadable::Loading => loading_line(theme).into_any_element(),
            Loadable::Failed { message } => retry_block(
                theme,
                &message,
                "retry-home",
                cx.listener(|this, _, _, cx| {
                    this.home = Loadable::NotRequested;
                    cx.notify();
                }),
            )
            .into_any_element(),
            Loadable::Ready(sections) if sections.is_empty() => {
                empty_line(theme, "Nothing here yet.").into_any_element()
            }
            Loadable::Ready(sections) => {
                let mut section_elements = Vec::new();
                for section in sections {
                    section_elements.push(self.home_section(theme, section, cx));
                }
                div()
                    .flex()
                    .flex_col()
                    .gap(theme.gap)
                    .children(section_elements)
                    .into_any_element()
            }
        };

        div()
            .flex()
            .flex_col()
            .gap(theme.gap)
            .p(theme.page_padding)
            .child(body)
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
            .child(
                div()
                    .text_color(theme.text)
                    .type_title2()
                    .child(section.title),
            )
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
            HomeItem::Playlist(playlist) => {
                self.playlist_card(theme, playlist, cx).into_any_element()
            }
            HomeItem::Artist(artist) => self.artist_card(theme, artist, cx).into_any_element(),
        }
    }

    pub(crate) fn album_card(
        &mut self,
        theme: &Theme,
        album: Album,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = album.id.clone();
        let cover = self.cover(
            theme,
            album.id.as_str(),
            album.cover.as_ref(),
            theme.cover_size,
            cx,
        );
        let artist = self.artist_link(
            theme,
            &album.artist_id,
            album.artist_name.clone().into(),
            cx,
        );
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
            .child(cover)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme.gap_small)
                    .child(
                        // `min_w(0)` + `truncate()`: a card is a fixed width, and a long title
                        // ("Clair Obscur: Expedition 33 (Original Soundtrack)") used to run
                        // straight over the next card.
                        div()
                            .min_w(px(0.0))
                            .truncate()
                            .text_color(theme.text)
                            .type_title3()
                            .child(album.title),
                    )
                    .when(album.explicit, |row| row.child(explicit_badge(theme)))
                    .when(album.ai, |row| {
                        row.child(ai_badge(theme, format!("album-card-{}", album.id)))
                    }),
            )
            .child(artist)
    }

    pub(crate) fn playlist_card(
        &mut self,
        theme: &Theme,
        playlist: Playlist,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = playlist.id.clone();
        let cover = self.playlist_cover(theme, &playlist, theme.cover_size, None, cx);
        div()
            .id(SharedString::from(format!("playlist-{}", playlist.id)))
            .flex()
            .flex_col()
            .w(theme.cover_size)
            .gap(theme.gap_small)
            .cursor_pointer()
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.navigate(NavAction::OpenPlaylist(id.clone()), cx);
            }))
            .child(cover)
            .child(
                div()
                    .min_w(px(0.0))
                    .truncate()
                    .text_color(theme.text)
                    .type_title3()
                    .child(playlist.name),
            )
            .child(
                div()
                    .text_color(theme.text_muted)
                    .type_caption()
                    .numeric()
                    .child(format!("{} tracks", playlist.track_count)),
            )
    }

    pub(crate) fn artist_card(
        &mut self,
        theme: &Theme,
        artist: Artist,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = artist.id.clone();
        let cover = self.cover(
            theme,
            artist.id.as_str(),
            artist.picture.as_ref(),
            theme.cover_size,
            cx,
        );
        div()
            .id(SharedString::from(format!("artist-{}", artist.id)))
            .flex()
            .flex_col()
            .w(theme.cover_size)
            .gap(theme.gap_small)
            .cursor_pointer()
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.navigate(NavAction::OpenArtist(id.clone()), cx);
            }))
            .child(cover)
            .child(
                div()
                    .min_w(px(0.0))
                    .truncate()
                    .text_color(theme.text)
                    .type_title3()
                    .child(artist.name),
            )
    }
}
