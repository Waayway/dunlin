use app_core::{Album, Artist, HomeItem, HomeSection, LoginState, Playlist};
use gpui::{AnyElement, Context, IntoElement, SharedString, Styled, div, prelude::*, px};

use crate::app::AppShell;
use crate::components::badges::{ai_badge, explicit_badge};
use crate::components::status::{empty_line, loading_line, retry_block};
use crate::loadable::Loadable;
use crate::nav::NavAction;
use crate::text::plural;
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
                // One click retries the page, the sidebar's playlists and the
                // favorites hearts together (D41) — the three of them failing at once
                // (all from the same offline moment) used to need three separate
                // retries scattered across the window.
                cx.listener(|this, _, _, cx| {
                    this.home = Loadable::NotRequested;
                    this.playlists = Loadable::NotRequested;
                    this.retry_failed_favorites(cx);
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
        let owner = self.playlist_owner_label(&playlist);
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
            .when_some(owner, |card, label| {
                card.child(
                    div()
                        .text_color(theme.text_muted)
                        .type_caption()
                        .child(label),
                )
            })
            .child(
                div()
                    .text_color(theme.text_muted)
                    .type_caption()
                    .numeric()
                    .child(plural(playlist.track_count as usize, "track")),
            )
    }

    /// "By you" for the signed-in user's own playlists, "By {creator}" for anyone
    /// else's — the owner's own answer to the style guide's open question, applied
    /// wherever a playlist is a card (home, My Collection).
    fn playlist_owner_label(&self, playlist: &Playlist) -> Option<String> {
        let signed_in_user = match self.services.session.state() {
            LoginState::LoggedIn { user } => Some(user),
            _ => None,
        };
        owner_label(playlist.creator.as_deref(), signed_in_user.as_deref())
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

/// "By you" when `creator` is the signed-in user, "By {creator}" for anyone else's,
/// `None` when TIDAL gave no creator name at all. `creator` carries the account's
/// display name for an own playlist (never a raw TIDAL user id — see `Playlist::creator`'s
/// own doc), the same string `signed_in_user` carries, so a plain comparison is enough.
fn owner_label(creator: Option<&str>, signed_in_user: Option<&str>) -> Option<String> {
    let creator = creator?;
    if signed_in_user == Some(creator) {
        Some("By you".to_string())
    } else {
        Some(format!("By {creator}"))
    }
}

#[cfg(test)]
mod owner_label_tests {
    use super::*;

    #[test]
    fn the_signed_in_users_own_playlist_says_by_you() {
        assert_eq!(
            owner_label(Some("thijs@example.com"), Some("thijs@example.com")),
            Some("By you".to_string())
        );
    }

    #[test]
    fn someone_elses_playlist_names_them() {
        assert_eq!(
            owner_label(Some("Nova Fenwick"), Some("thijs@example.com")),
            Some("By Nova Fenwick".to_string())
        );
    }

    #[test]
    fn no_creator_at_all_shows_no_line() {
        assert_eq!(owner_label(None, Some("thijs@example.com")), None);
    }

    #[test]
    fn signed_out_still_names_the_creator() {
        assert_eq!(
            owner_label(Some("Nova Fenwick"), None),
            Some("By Nova Fenwick".to_string())
        );
    }
}
