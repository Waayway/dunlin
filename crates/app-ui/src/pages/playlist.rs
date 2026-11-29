use app_core::{PlayContext, PlaylistDetail, PlaylistId};
use gpui::{AnyElement, Context, IntoElement, SharedString, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::components::status::{empty_line, loading_line, retry_block};
use crate::components::track_row::TrackRowOptions;
use crate::loadable::Loadable;
use crate::menu_state::MenuTarget;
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
        let cover = self.playlist_cover(
            theme,
            &detail.playlist,
            theme.cover_size,
            Some(&detail.tracks),
            cx,
        );

        let tracks = detail.tracks.clone();
        tracing::debug!(target: "app_ui::render", page = "playlist", rows = tracks.len());
        let context = PlayContext::Playlist(detail.playlist.id.clone());
        let mut track_rows = Vec::new();
        for (index, track) in tracks.iter().enumerate() {
            // A playlist's rows get one extra control the catalog pages do not have:
            // taking this entry out of the playlist (by position — see
            // `Library::remove_track_from_playlist`).
            let remove = self
                .playlist_remove_button(theme, &detail.playlist.id, index, cx)
                .into_any_element();
            track_rows.push(self.track_row_with(
                theme,
                track,
                TrackRowOptions {
                    trailing: vec![remove],
                    ..TrackRowOptions::play_from(
                        track,
                        tracks.clone(),
                        index,
                        context.clone(),
                        detail.playlist.name.clone(),
                    )
                },
                cx,
            ));
        }
        let favorite = self.favorite_playlist_button(theme, &detail.playlist.id, cx);
        let menu = self.menu_button(
            theme,
            MenuTarget::Playlist {
                playlist: detail.playlist.clone(),
                tracks: tracks.clone(),
            },
            &format!("playlist-{}", detail.playlist.id),
            cx,
        );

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
                                    .child(favorite)
                                    .child(menu),
                            )
                            .when_some(detail.playlist.creator.clone(), |column, creator| {
                                column.child(
                                    div()
                                        .text_color(theme.text_muted)
                                        .child(format!("By {creator}")),
                                )
                            })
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

    fn playlist_remove_button(
        &mut self,
        theme: &Theme,
        playlist: &PlaylistId,
        index: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let target = playlist.clone();
        div()
            .id(SharedString::from(format!(
                "playlist-remove-{playlist}-{index}"
            )))
            .px(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .text_color(theme.text_muted)
            .hover(|row| row.text_color(theme.danger))
            .on_click(cx.listener(move |this, _event, _window, cx| {
                // Otherwise the row underneath would start playing the track as well.
                cx.stop_propagation();
                this.remove_track_from_playlist(target.clone(), index, cx);
            }))
            .child("✕")
    }
}
