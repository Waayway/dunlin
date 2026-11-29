use app_core::AlbumDetail;
use gpui::{AnyElement, Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::components::badges::explicit_badge;
use crate::components::status::{loading_line, retry_block};
use crate::components::track_row::{RowPosition, TrackRowOptions};
use crate::loadable::Loadable;
use crate::nav::{NavAction, Route};
use crate::theme::Theme;

impl AppShell {
    pub(crate) fn render_album(
        &mut self,
        theme: &Theme,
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
            Loadable::Ready(detail) => self.album_detail_view(theme, detail, cx).into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .gap(theme.gap)
            .p(theme.padding)
            .child(back)
            .child(body)
    }

    fn album_detail_view(
        &mut self,
        theme: &Theme,
        detail: AlbumDetail,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let tracks = detail.tracks.clone();
        tracing::debug!(target: "app_ui::render", page = "album", rows = tracks.len());
        let context = app_core::PlayContext::Album(detail.album.id.clone());
        // The disc-number prefix ("1-3") only earns its place once the album actually
        // has more than one disc; a single-disc album just shows the track number.
        let multi_disc = tracks.iter().map(|t| t.disc_number).max().unwrap_or(1) > 1;
        let mut track_rows = Vec::new();
        for (index, track) in tracks.iter().enumerate() {
            track_rows.push(self.track_row_with(
                theme,
                track,
                TrackRowOptions {
                    position: RowPosition::Track { multi_disc },
                    ..TrackRowOptions::play_from(
                        track,
                        tracks.clone(),
                        index,
                        context.clone(),
                        detail.album.title.clone(),
                    )
                },
                cx,
            ));
        }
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
        let favorite = self.favorite_album_button(theme, &detail.album.id, cx);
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
                tracks: tracks.clone(),
            },
            &format!("album-{}", detail.album.id),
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
                                            .child(detail.album.title.clone()),
                                    )
                                    .when(detail.album.explicit, |row| {
                                        row.child(explicit_badge(theme))
                                    })
                                    .child(favorite)
                                    .child(menu),
                            )
                            .child(artist)
                            .child(div().text_color(theme.text_muted).child(
                                match detail.album.release_year {
                                    Some(year) => year.to_string(),
                                    None => String::new(),
                                },
                            )),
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
