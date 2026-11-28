use app_core::{PlayContext, Track};
use gpui::{
    AnyElement, Context, IntoElement, MouseButton, MouseDownEvent, SharedString, Styled, div,
    prelude::*, px,
};

use crate::app::AppShell;
use crate::components::badges::{explicit_badge, quality_badge};
use crate::menu_state::MenuTarget;
use crate::nav::Route;
use crate::theme::Theme;

/// What clicking a track row does. Catalog pages start a fresh queue from the list the
/// row came from; the queue page jumps within the queue it is already showing.
#[derive(Debug, Clone)]
pub(crate) enum TrackRowClick {
    PlayFrom {
        tracks: Vec<Track>,
        index: usize,
        context: PlayContext,
        context_title: String,
    },
    JumpInQueue(usize),
    JumpInUserQueue(usize),
}

/// What a row's leading number column shows. Catalog pages show the track's own album
/// position; the queue page's sections show a 1-based position within that section —
/// never the album track number, which a mixed-source queue would render as a
/// meaningless repeating 1/2/3/....
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowPosition {
    Track,
    Index(usize),
}

impl RowPosition {
    fn label(self, track: &Track) -> String {
        match self {
            RowPosition::Track => track.track_number.to_string(),
            RowPosition::Index(index) => index.to_string(),
        }
    }
}

/// Everything a track row varies by beyond the track itself. Built by
/// `TrackRowOptions::play_from` for the catalog pages and filled in by hand (trailing
/// controls, the now-playing highlight) by the queue page.
pub(crate) struct TrackRowOptions {
    /// Appended to this row's element ids, so a track appearing twice in one list (a
    /// queue can hold the same track more than once) still gets unique ids.
    pub(crate) key: String,
    pub(crate) click: TrackRowClick,
    /// Extra controls shown at the end of the row (the queue page's remove/move
    /// buttons); built by the caller so this component stays generic.
    pub(crate) trailing: Vec<AnyElement>,
    pub(crate) highlight: bool,
    pub(crate) position: RowPosition,
}

impl TrackRowOptions {
    pub(crate) fn play_from(
        track: &Track,
        tracks: Vec<Track>,
        index: usize,
        context: PlayContext,
        context_title: impl Into<String>,
    ) -> Self {
        Self {
            key: track.id.as_str().to_string(),
            click: TrackRowClick::PlayFrom {
                tracks,
                index,
                context,
                context_title: context_title.into(),
            },
            trailing: Vec::new(),
            highlight: false,
            position: RowPosition::Track,
        }
    }
}

impl AppShell {
    /// A single clickable track row. Clicking it loads `tracks` into the player, starting at
    /// `index`, so Next/Previous move through the same list the row came from. `context`/
    /// `context_title` are what that queue is being started from (album/playlist/search/...)
    /// and its display name, passed straight through to `Player::load_queue`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn track_row(
        &mut self,
        theme: &Theme,
        track: &Track,
        tracks: Vec<Track>,
        index: usize,
        context: PlayContext,
        context_title: String,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        self.track_row_with(
            theme,
            track,
            TrackRowOptions::play_from(track, tracks, index, context, context_title),
            cx,
        )
    }

    /// [`Self::track_row`] with the click action, trailing controls and highlight spelled
    /// out — what the queue page builds its rows from, so there is one track row in the
    /// app rather than two that drift apart.
    pub(crate) fn track_row_with(
        &mut self,
        theme: &Theme,
        track: &Track,
        options: TrackRowOptions,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let TrackRowOptions {
            key,
            click,
            trailing,
            highlight,
            position,
        } = options;
        let position_label = position.label(track);
        let cover = self.cover(theme, track.id.as_str(), track.cover.as_ref(), px(32.0), cx);
        let artist = self.artist_link(
            theme,
            &track.artist_id,
            track.artist_name.clone().into(),
            cx,
        );
        // Omitted on the track's own album page — a link back to the page already
        // showing would be a pointless reload, not a useful link.
        let on_its_own_album_page =
            matches!(self.route(), Route::Album(id) if *id == track.album_id);
        let album: Option<AnyElement> = if on_its_own_album_page {
            None
        } else {
            Some(
                self.album_link(theme, &track.album_id, track.album_title.clone().into(), cx)
                    .into_any_element(),
            )
        };
        let favorite = self.favorite_track_button(theme, &track.id, &key, cx);
        let target = MenuTarget::Track(track.clone());
        let right_click_target = target.clone();
        let menu = self.menu_button(theme, target, &key, cx);
        div()
            .id(SharedString::from(format!("track-{key}")))
            .h(theme.row_height)
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap)
            .px(theme.gap)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .when(highlight, |row| row.bg(theme.surface_active))
            .hover(|row| row.bg(theme.surface_hover))
            .on_click(
                cx.listener(move |this, _event, _window, cx| match click.clone() {
                    TrackRowClick::PlayFrom {
                        tracks,
                        index,
                        context,
                        context_title,
                    } => this.play_track_now(tracks, index, context, context_title, cx),
                    TrackRowClick::JumpInQueue(index) => this.dispatch_queue_jump(index, cx),
                    TrackRowClick::JumpInUserQueue(index) => {
                        this.dispatch_user_queue_jump(index, cx)
                    }
                }),
            )
            .child(
                div()
                    .w(px(28.0))
                    .text_color(theme.text_muted)
                    .child(position_label),
            )
            .child(cover)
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
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme.gap_small)
                            .child(artist)
                            .when_some(album, |row, album| {
                                row.child(div().text_color(theme.text_muted).child("·"))
                                    .child(album)
                            }),
                    ),
            )
            .child(favorite)
            .child(quality_badge(theme, track.quality.badge_label()))
            .child(
                div()
                    .w(px(48.0))
                    .text_color(theme.text_muted)
                    .child(track.duration.to_string()),
            )
            .children(trailing)
            .child(menu)
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                    cx.stop_propagation();
                    this.open_menu(right_click_target.clone(), event.position, cx);
                }),
            )
    }
}
