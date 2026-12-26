use app_core::{ArtistDetail, PlayContext};
use gpui::{AnyElement, Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::components::status::{empty_line, loading_line, retry_block};
use crate::loadable::Loadable;
use crate::nav::{NavAction, Route};
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

impl AppShell {
    pub(crate) fn render_artist(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let back = self.back_button(theme, cx);
        let body: AnyElement = match self.current_artist.clone() {
            Loadable::NotRequested | Loadable::Loading => loading_line(theme).into_any_element(),
            Loadable::Failed { message } => retry_block(
                theme,
                &message,
                "retry-artist",
                cx.listener(|this, _, _, cx| {
                    if let Route::Artist(id) = this.route().clone() {
                        this.navigate(NavAction::OpenArtist(id), cx);
                    }
                }),
            )
            .into_any_element(),
            Loadable::Ready(detail) if detail.top_tracks.is_empty() && detail.albums.is_empty() => {
                empty_line(theme, "Nothing from this artist yet.").into_any_element()
            }
            Loadable::Ready(detail) => self
                .artist_detail_view(theme, detail, cx)
                .into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .gap(theme.gap)
            .p(theme.page_padding)
            .child(back)
            .child(body)
    }

    fn artist_detail_view(
        &mut self,
        theme: &Theme,
        detail: ArtistDetail,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let picture = self.artist_cover(
            detail.artist.id.as_str(),
            detail.artist.picture.as_ref(),
            theme.cover_size,
            cx,
        );

        let top_tracks = detail.top_tracks.clone();
        let context = PlayContext::Artist(detail.artist.id.clone());
        let current_track_id = self
            .services
            .player
            .state()
            .current_track()
            .map(|t| t.id.clone());
        let mut track_rows = Vec::new();
        for (index, track) in top_tracks.iter().enumerate() {
            track_rows.push(self.track_row(
                theme,
                track,
                top_tracks.clone(),
                index,
                context.clone(),
                detail.artist.name.clone(),
                current_track_id.as_ref(),
                cx,
            ));
        }

        let mut album_cards = Vec::new();
        for album in detail.albums {
            album_cards.push(self.album_card(theme, album, cx));
        }
        let favorite =
            self.favorite_artist_button(theme, &detail.artist.id, &detail.artist.name, cx);
        // D-10: plays/shuffles the top tracks list — there is no "full discography" list
        // on this page for the header to play instead.
        let actions = (!top_tracks.is_empty()).then(|| {
            (
                self.header_play_button(
                    theme,
                    &format!("artist-{}", detail.artist.id),
                    top_tracks.clone(),
                    context.clone(),
                    detail.artist.name.clone(),
                    cx,
                ),
                self.header_shuffle_button(
                    theme,
                    &format!("artist-{}", detail.artist.id),
                    top_tracks.clone(),
                    context.clone(),
                    detail.artist.name.clone(),
                    cx,
                ),
            )
        });

        div()
            .flex()
            .flex_col()
            .gap(theme.gap)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme.gap)
                    .child(picture)
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme.gap_small)
                            .child(
                                div()
                                    .text_color(theme.text)
                                    .type_title1()
                                    .child(detail.artist.name.clone()),
                            )
                            .child(favorite),
                    )
                    .when_some(actions, |row, (play, shuffle)| {
                        row.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(theme.gap_small)
                                .child(play)
                                .child(shuffle),
                        )
                    }),
            )
            .when(!track_rows.is_empty(), |column| {
                column
                    .child(
                        div()
                            .text_color(theme.text)
                            .type_title2()
                            .child("Top tracks"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme.gap_small)
                            .children(track_rows),
                    )
            })
            .when(!album_cards.is_empty(), |column| {
                column
                    .child(
                        div()
                            .text_color(theme.text)
                            .type_title2()
                            .mt(theme.gap)
                            .child("Albums"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(theme.gap)
                            .children(album_cards),
                    )
            })
    }
}
