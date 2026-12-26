use app_catalog::TrackListKind;
use app_core::AlbumDetail;
use gpui::{
    AnyElement, Context, IntoElement, Pixels, SharedString, Styled, Window, div, prelude::*,
};

use crate::app::AppShell;
use crate::components::badges::{ai_badge, explicit_badge};
use crate::components::status::{detail_page_frame, loading_line, retry_block};
use crate::components::track_list;
use crate::components::track_row::{MIN_NUMBER_CHARS, RowPosition, TrackRowOptions};
use crate::loadable::Loadable;
use crate::nav::{NavAction, Route};
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

/// The album header's fixed slot height: the virtual list needs every item's exact
/// height up front (see `track_list::virtual_list`'s doc), so the header's info column
/// is capped to `theme.cover_size` and clips rather than wrapping past it.
fn header_slot_height(theme: &Theme) -> Pixels {
    theme.cover_size
}

impl AppShell {
    pub(crate) fn render_album(
        &mut self,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let back = self.back_button(theme, cx);
        let body: AnyElement = match self.current_album.clone() {
            Loadable::NotRequested | Loadable::Loading => loading_line(theme).into_any_element(),
            Loadable::Failed { message } => retry_block(
                theme,
                &message,
                "retry-album",
                cx.listener(|this, _, _, cx| {
                    if let Route::Album(id) = this.route().clone() {
                        this.navigate(NavAction::OpenAlbum(id), cx);
                    }
                }),
            )
            .into_any_element(),
            Loadable::Ready(detail) => self.album_detail_view(theme, detail, window, cx),
        };
        detail_page_frame(theme, back, body)
    }

    fn album_detail_view(
        &mut self,
        theme: &Theme,
        detail: AlbumDetail,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Rendered in the order this album was last sorted into (remembered per album id
        // in settings), and `play_from` gets the same sorted vector so the queue follows
        // what is on screen.
        let list = TrackListKind::Album.list_id(detail.album.id.as_str());
        let tracks = self.sorted_rows(&list, detail.tracks.clone());
        tracing::debug!(target: "app_ui::render", page = "album", rows = tracks.len());
        // D-11: fetched once for the whole list, not per row — every row's own position
        // in `tracks` is then just a comparison against this one id.
        let current_track_id = self
            .services
            .player
            .state()
            .current_track()
            .map(|t| t.id.clone());
        // The disc-number prefix ("1-3") only earns its place once the album actually
        // has more than one disc; a single-disc album just shows the track number.
        let multi_disc = tracks.iter().map(|t| t.disc_number).max().unwrap_or(1) > 1;
        // "2-14" is wider than "14": size the column for the longest label this album prints.
        let number_chars = tracks
            .iter()
            .map(|t| RowPosition::Track { multi_disc }.label(t).chars().count())
            .max()
            .unwrap_or(0)
            .max(MIN_NUMBER_CHARS);
        let theme = *theme;
        let sizes = track_list::item_heights(
            tracks.len(),
            theme.row_height,
            Some(header_slot_height(&theme)),
        );
        let list_id = SharedString::from(format!("album-{}", detail.album.id));

        track_list::virtual_list(
            list_id,
            sizes,
            theme.gap_small,
            window,
            cx,
            move |this, item_index, _window, cx| match track_list::row_for_item(item_index, true) {
                None => this.album_header(&theme, &detail, cx),
                Some(index) => {
                    let track = &tracks[index];
                    let context = app_core::PlayContext::Album(detail.album.id.clone());
                    this.track_row_with(
                        &theme,
                        track,
                        TrackRowOptions {
                            position: RowPosition::Track { multi_disc },
                            number_chars,
                            playing: current_track_id.as_ref() == Some(&track.id),
                            ..TrackRowOptions::play_from(
                                track,
                                tracks.clone(),
                                index,
                                context,
                                detail.album.title.clone(),
                            )
                        },
                        cx,
                    )
                    .into_any_element()
                }
            },
        )
    }

    fn album_header(
        &mut self,
        theme: &Theme,
        detail: &AlbumDetail,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let cover = self.cover(
            theme,
            detail.album.id.as_str(),
            detail.album.cover.as_ref(),
            theme.cover_size,
            cx,
        );
        let artist = self.artist_link(
            theme,
            &detail.album.artist_id,
            detail.album.artist_name.clone().into(),
            cx,
        );
        let favorite = self.favorite_album_button(theme, &detail.album.id, &detail.album.title, cx);
        // The album header's own context menu: the same component the track rows use,
        // with the album's tracks handed in so "Play next"/"Add to playlist" can act.
        let menu = self.menu_button(
            theme,
            crate::menu_state::MenuTarget::Album {
                id: detail.album.id.clone(),
                artist: Some((
                    detail.album.artist_id.clone(),
                    detail.album.artist_name.clone(),
                )),
                tracks: detail.tracks.clone(),
            },
            &format!("album-{}", detail.album.id),
            cx,
        );
        let sort = self.sort_button(
            theme,
            TrackListKind::Album,
            TrackListKind::Album.list_id(detail.album.id.as_str()),
            cx,
        );
        // D-10: hidden for the one case this header renders with nothing to play — an
        // album TIDAL returned with an empty track list.
        let actions = (!detail.tracks.is_empty()).then(|| {
            (
                self.header_play_button(
                    theme,
                    &format!("album-{}", detail.album.id),
                    detail.tracks.clone(),
                    app_core::PlayContext::Album(detail.album.id.clone()),
                    detail.album.title.clone(),
                    cx,
                ),
                self.header_shuffle_button(
                    theme,
                    &format!("album-{}", detail.album.id),
                    detail.tracks.clone(),
                    app_core::PlayContext::Album(detail.album.id.clone()),
                    detail.album.title.clone(),
                    cx,
                ),
            )
        });
        let meta = [
            detail.album.release_year.map(|year| year.to_string()),
            Some(crate::text::plural(detail.tracks.len(), "track")),
            Some(crate::text::total_minutes_label(&detail.tracks)),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");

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
                                            .child(detail.album.title.clone()),
                                    )
                                    .when(detail.album.explicit, |row| {
                                        row.child(explicit_badge(theme))
                                    })
                                    .when(detail.album.ai, |row| {
                                        row.child(ai_badge(
                                            theme,
                                            format!("album-header-{}", detail.album.id),
                                        ))
                                    })
                                    .child(favorite)
                                    .child(menu)
                                    .child(sort),
                            )
                            .child(artist)
                            .child(
                                div()
                                    .text_color(theme.text_muted)
                                    .type_caption()
                                    .numeric()
                                    .child(meta),
                            )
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
