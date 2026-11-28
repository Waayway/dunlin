use app_core::{Album, Track};
use gpui::{AnyElement, Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::components::status::{empty_line, loading_line, retry_block};
use crate::loadable::Loadable;
use crate::theme::Theme;

/// The signed-in user's favorites, loaded together so the page has one `Loadable`.
#[derive(Debug, Clone)]
pub(crate) struct CollectionData {
    pub(crate) favorite_albums: Vec<Album>,
    pub(crate) favorite_tracks: Vec<Track>,
}

impl AppShell {
    pub(crate) fn render_collection(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        if matches!(self.collection, Loadable::NotRequested) {
            self.collection = Loadable::Loading;
            let library = self.services.library.clone();
            self.load(
                cx,
                async move {
                    let favorite_albums = library.favorite_albums().await?;
                    let favorite_tracks = library.favorite_tracks().await?;
                    Ok(CollectionData {
                        favorite_albums,
                        favorite_tracks,
                    })
                },
                |shell, loaded| shell.collection = loaded,
            );
        }

        let body: AnyElement = match self.collection.clone() {
            Loadable::NotRequested | Loadable::Loading => loading_line(theme).into_any_element(),
            Loadable::Failed { message } => retry_block(
                theme,
                &message,
                "retry-collection",
                cx.listener(|this, _, _, cx| {
                    this.collection = Loadable::NotRequested;
                    cx.notify();
                }),
            )
            .into_any_element(),
            Loadable::Ready(data)
                if data.favorite_albums.is_empty() && data.favorite_tracks.is_empty() =>
            {
                empty_line(theme, "No favorites yet.").into_any_element()
            }
            Loadable::Ready(data) => self.collection_view(theme, data, cx).into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .gap(theme.gap)
            .p(theme.padding)
            .child(body)
    }

    fn collection_view(
        &mut self,
        theme: &Theme,
        data: CollectionData,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut album_cards = Vec::new();
        for album in data.favorite_albums {
            album_cards.push(self.album_card(theme, album, cx));
        }

        let mut track_rows = Vec::new();
        for (index, track) in data.favorite_tracks.iter().enumerate() {
            track_rows.push(self.track_row(
                theme,
                track,
                data.favorite_tracks.clone(),
                index,
                app_core::PlayContext::Favorites,
                cx,
            ));
        }

        div()
            .flex()
            .flex_col()
            .gap(theme.gap)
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
