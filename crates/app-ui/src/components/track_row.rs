use app_core::{PlayContext, Track};
use gpui::{Context, IntoElement, SharedString, Styled, div, prelude::*, px};

use crate::app::AppShell;
use crate::components::badges::{explicit_badge, quality_badge};
use crate::theme::Theme;

impl AppShell {
    /// A single clickable track row. Clicking it loads `tracks` into the player, starting at
    /// `index`, so Next/Previous move through the same list the row came from. `context` is
    /// what that queue is being started from (album/playlist/search/...), passed straight
    /// through to `Player::load_queue` for play reporting.
    pub(crate) fn track_row(
        &mut self,
        theme: &Theme,
        track: &Track,
        tracks: Vec<Track>,
        index: usize,
        context: PlayContext,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = SharedString::from(format!("track-{}", track.id));
        div()
            .id(id)
            .h(theme.row_height)
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap)
            .px(theme.gap)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .hover(|row| row.bg(theme.surface_hover))
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.play_track_now(tracks.clone(), index, context.clone(), cx);
            }))
            .child(
                div()
                    .w(px(28.0))
                    .text_color(theme.text_muted)
                    .child(track.track_number.to_string()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme.gap_small)
                            .child(div().text_color(theme.text).child(track.title.clone()))
                            .when(track.explicit, |row| row.child(explicit_badge(theme))),
                    )
                    .child(
                        div()
                            .text_color(theme.text_muted)
                            .child(track.artist_name.clone()),
                    ),
            )
            .child(quality_badge(theme, track.quality.badge_label()))
            .child(
                div()
                    .w(px(48.0))
                    .text_color(theme.text_muted)
                    .child(track.duration.to_string()),
            )
    }
}
