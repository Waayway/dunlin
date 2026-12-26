use app_catalog::TrackListKind;
use app_core::{PlayContext, PlaylistDetail};
use gpui::{
    AnyElement, Context, IntoElement, Pixels, SharedString, Styled, Window, div, prelude::*,
};

use crate::app::AppShell;
use crate::components::status::{detail_page_frame, empty_line, loading_line, retry_block};
use crate::components::track_list;
use crate::components::track_row::TrackRowOptions;
use crate::loadable::Loadable;
use crate::menu_state::MenuTarget;
use crate::nav::{NavAction, Route};
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

/// The playlist header's fixed slot height: the virtual list needs every item's exact
/// height up front (see `track_list::virtual_list`'s doc), so the header's info column
/// is capped to `theme.cover_size` and clips rather than wrapping past it.
fn header_slot_height(theme: &Theme) -> Pixels {
    theme.cover_size
}

impl AppShell {
    pub(crate) fn render_playlist(
        &mut self,
        theme: &Theme,
        window: &mut Window,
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
            // The header still renders for an empty playlist (D-16): it is the only
            // place the page offers rename/delete, and a freshly created playlist
            // lands here with nothing in it yet.
            Loadable::Ready(detail) if detail.tracks.is_empty() => {
                let header = self.playlist_header(theme, &detail, cx);
                div()
                    .flex()
                    .flex_col()
                    .gap(theme.gap)
                    .child(header)
                    .child(empty_line(theme, "No tracks in this playlist yet."))
                    .into_any_element()
            }
            Loadable::Ready(detail) => self.playlist_detail_view(theme, detail, window, cx),
        };
        detail_page_frame(theme, back, body)
    }

    fn playlist_detail_view(
        &mut self,
        theme: &Theme,
        detail: PlaylistDetail,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // The rows are rendered in the order this list was last sorted into (remembered
        // per playlist id in settings); `TrackRowOptions::play_from` is handed the same
        // sorted vector, so playing row 3 plays what row 3 shows and the queue follows
        // the order on screen.
        let list = TrackListKind::Playlist.list_id(detail.playlist.id.as_str());
        let tracks = self.sorted_rows(&list, detail.tracks.clone());
        tracing::debug!(target: "app_ui::render", page = "playlist", rows = tracks.len());
        // D-11: fetched once for the whole list, not per row.
        let current_track_id = self
            .services
            .player
            .state()
            .current_track()
            .map(|t| t.id.clone());
        let theme = *theme;
        let sizes = track_list::item_heights(
            tracks.len(),
            theme.row_height,
            Some(header_slot_height(&theme)),
        );
        let list_id = SharedString::from(format!("playlist-{}", detail.playlist.id));

        track_list::virtual_list(
            list_id,
            sizes,
            theme.gap_small,
            window,
            cx,
            move |this, item_index, _window, cx| match track_list::row_for_item(item_index, true) {
                None => this.playlist_header(&theme, &detail, cx),
                Some(index) => {
                    let track = &tracks[index];
                    let context = PlayContext::Playlist(detail.playlist.id.clone());
                    // Taking this entry out of the playlist lives in the row's own
                    // "⋯" menu (`MenuTarget::PlaylistTrack`), keyed by its fetch
                    // position — never this row's index on screen, which a sort or a
                    // block/clean filter can move away from the entry it once matched
                    // (D-1). A track somehow missing a position (never happens past a
                    // real fetch) simply gets no "Remove from playlist" row.
                    let remove_from_playlist = track
                        .meta
                        .playlist_position
                        .map(|position| (detail.playlist.id.clone(), position as usize));
                    this.track_row_with(
                        &theme,
                        track,
                        TrackRowOptions {
                            remove_from_playlist,
                            playing: current_track_id.as_ref() == Some(&track.id),
                            ..TrackRowOptions::play_from(
                                track,
                                tracks.clone(),
                                index,
                                context,
                                detail.playlist.name.clone(),
                            )
                        },
                        cx,
                    )
                    .into_any_element()
                }
            },
        )
    }

    fn playlist_header(
        &mut self,
        theme: &Theme,
        detail: &PlaylistDetail,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let cover = self.playlist_cover(
            theme,
            &detail.playlist,
            theme.cover_size,
            Some(&detail.tracks),
            cx,
        );
        let favorite =
            self.favorite_playlist_button(theme, &detail.playlist.id, &detail.playlist.name, cx);
        let menu = self.menu_button(
            theme,
            MenuTarget::Playlist {
                playlist: detail.playlist.clone(),
                tracks: detail.tracks.clone(),
            },
            &format!("playlist-{}", detail.playlist.id),
            cx,
        );
        let sort = self.sort_button(
            theme,
            TrackListKind::Playlist,
            TrackListKind::Playlist.list_id(detail.playlist.id.as_str()),
            cx,
        );
        // D-10: the empty-playlist branch (D-16) also renders this header, where there
        // is nothing to play yet.
        let actions = (!detail.tracks.is_empty()).then(|| {
            (
                self.header_play_button(
                    theme,
                    &format!("playlist-{}", detail.playlist.id),
                    detail.tracks.clone(),
                    PlayContext::Playlist(detail.playlist.id.clone()),
                    detail.playlist.name.clone(),
                    cx,
                ),
                self.header_shuffle_button(
                    theme,
                    &format!("playlist-{}", detail.playlist.id),
                    detail.tracks.clone(),
                    PlayContext::Playlist(detail.playlist.id.clone()),
                    detail.playlist.name.clone(),
                    cx,
                ),
            )
        });
        let meta = format!(
            "{} · {}",
            crate::text::plural(detail.playlist.track_count as usize, "track"),
            crate::text::total_minutes_label(&detail.tracks)
        );

        div()
            .h(header_slot_height(theme))
            .child(
                div()
                    .h(theme.cover_size)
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
                            .h(theme.cover_size)
                            .overflow_hidden()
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
                                            .child(detail.playlist.name.clone()),
                                    )
                                    .child(favorite)
                                    .child(menu)
                                    .child(sort),
                            )
                            .when_some(detail.playlist.creator.clone(), |column, creator| {
                                column.child(
                                    div()
                                        .text_color(theme.text_muted)
                                        .type_caption()
                                        .child(format!("By {creator}")),
                                )
                            })
                            .child(
                                div()
                                    .text_color(theme.text_muted)
                                    .type_caption()
                                    .numeric()
                                    .child(meta),
                            )
                            .when_some(detail.playlist.description.clone(), |column, text| {
                                column.child(
                                    div()
                                        .text_color(theme.text_muted)
                                        .type_caption()
                                        .child(text),
                                )
                            })
                            .when_some(actions, |column, (play, shuffle)| {
                                column.child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(theme.gap_small)
                                        .child(play)
                                        .child(shuffle),
                                )
                            }),
                    ),
            )
            .into_any_element()
    }
}
