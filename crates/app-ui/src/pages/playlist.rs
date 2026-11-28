use app_core::{PlayContext, PlaylistDetail};
use gpui::{AnyElement, Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::components::status::{empty_line, loading_line, retry_block};
use crate::loadable::Loadable;
use crate::nav::{NavAction, Route};
use crate::theme::Theme;

impl AppShell {
    pub(crate) fn render_playlist(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let back = self.back_button(theme, cx);
        let body: AnyElement = match self.current_playlist.clone() {
            Loadable::NotRequested | Loadable::Loading => loading_line(theme).into_any_element(),
            Loadable::Failed { message } => retry_block(
                theme,
                &message,
                "retry-playlist",
                cx.listener(|this, _, _, cx| {
                    if let Route::Playlist(id) = this.route().clone() {
                        this.navigate(NavAction::OpenPlaylist(id), cx);
                    }
                }),
            )
            .into_any_element(),
            Loadable::Ready(detail) if detail.tracks.is_empty() => {
                empty_line(theme, "No tracks in this playlist yet.").into_any_element()
            }
            Loadable::Ready(detail) => self
                .playlist_detail_view(theme, detail, cx)
                .into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .gap(theme.gap)
            .p(theme.padding)
            .child(back)
            .child(body)
    }

    fn playlist_detail_view(
        &mut self,
        theme: &Theme,
        detail: PlaylistDetail,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let cover = self.cover(
            theme,
            detail.playlist.id.as_str(),
            detail.playlist.cover.as_ref(),
            theme.cover_size,
            cx,
        );

        let tracks = detail.tracks.clone();
        let context = PlayContext::Playlist(detail.playlist.id.clone());
        let mut track_rows = Vec::new();
        for (index, track) in tracks.iter().enumerate() {
            track_rows.push(self.track_row(
                theme,
                track,
                tracks.clone(),
                index,
                context.clone(),
                cx,
            ));
        }
        let favorite = self.favorite_playlist_button(theme, &detail.playlist.id, cx);

        div()
            .flex()
            .flex_col()
            .gap(theme.gap)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme.gap)
                    .items_center()
                    .child(cover)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme.gap_small)
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(theme.gap_small)
                                    .child(
                                        div()
                                            .text_color(theme.text)
                                            .child(detail.playlist.name.clone()),
                                    )
                                    .child(favorite),
                            )
                            .child(
                                div()
                                    .text_color(theme.text_muted)
                                    .child(format!("By {}", detail.playlist.creator)),
                            )
                            .child(
                                div()
                                    .text_color(theme.text_muted)
                                    .child(format!("{} tracks", detail.playlist.track_count)),
                            )
                            .when_some(detail.playlist.description.clone(), |column, text| {
                                column.child(div().text_color(theme.text_muted).child(text))
                            }),
                    ),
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
