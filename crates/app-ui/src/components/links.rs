use app_core::{AlbumId, ArtistId};
use gpui::{AnyElement, Context, IntoElement, SharedString, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::nav::NavAction;
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

impl AppShell {
    /// A clickable artist name, navigating to that artist's page. One implementation
    /// shared by track rows, the album header, home cards and search results, rather
    /// than five near-identical clickable-text renderings.
    pub(crate) fn artist_link(
        &mut self,
        theme: &Theme,
        id: &ArtistId,
        name: SharedString,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let target = id.clone();
        div()
            .id(SharedString::from(format!("artist-link-{id}")))
            .cursor_pointer()
            .text_color(theme.text_muted)
            .type_caption()
            .hover(|style| style.text_color(theme.text))
            .on_click(cx.listener(move |this, _event, _window, cx| {
                // These links are nearly always nested inside a card/row that is
                // itself clickable (open the album, play the track); without this the
                // click would also fire that outer handler.
                cx.stop_propagation();
                this.navigate(NavAction::OpenArtist(target.clone()), cx);
            }))
            .child(name)
    }

    /// A clickable album title, navigating to that album's page. See `artist_link`.
    pub(crate) fn album_link(
        &mut self,
        theme: &Theme,
        id: &AlbumId,
        title: SharedString,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let target = id.clone();
        div()
            .id(SharedString::from(format!("album-link-{id}")))
            .cursor_pointer()
            .text_color(theme.text_muted)
            .type_caption()
            .hover(|style| style.text_color(theme.text))
            .on_click(cx.listener(move |this, _event, _window, cx| {
                cx.stop_propagation();
                this.navigate(NavAction::OpenAlbum(target.clone()), cx);
            }))
            .child(title)
    }

    /// A "Back" link shown atop detail pages (artist, playlist, album). Still rendered
    /// at the start of history, just inert then — `NavAction::Back` is already a no-op
    /// in that state (see `nav::reduce`), so there is nothing extra to guard here.
    pub(crate) fn back_button(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        if !self.nav.can_go_back() {
            return div()
                .text_color(theme.text_muted)
                .child("< Back")
                .into_any_element();
        }
        div()
            .id("back-button")
            .cursor_pointer()
            .text_color(theme.text_muted)
            .hover(|style| style.text_color(theme.text))
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.navigate(NavAction::Back, cx);
            }))
            .child("< Back")
            .into_any_element()
    }
}
