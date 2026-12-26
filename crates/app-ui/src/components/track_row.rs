use app_core::{PlayContext, PlaylistId, Track, TrackId};
use gpui::assets::IconName;
use gpui::{
    AnyElement, Context, IntoElement, MouseButton, MouseDownEvent, SharedString, Styled, div,
    prelude::*, px,
};

use crate::app::AppShell;
use crate::components::badges::quality_badge;
use crate::components::icon::icon;
use crate::components::track_title::track_title_line;
use crate::menu_state::MenuTarget;
use crate::nav::Route;
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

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

/// What a row's leading number column shows. The album page is the only page that
/// shows a track's own position *on its album* (`Track`, with a "disc-track" prefix
/// when the album has more than one disc); every other list — playlist, search
/// results, artist top tracks, favorites, history, the queue sections — shows the
/// row's own 1-based position in *that list* (`Index`), never the album track number,
/// which a mixed-source list would render as a meaningless repeating 1/2/3/....
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowPosition {
    Track { multi_disc: bool },
    Index(usize),
}

impl RowPosition {
    pub(crate) fn label(self, track: &Track) -> String {
        match self {
            RowPosition::Track { multi_disc: true } => {
                format!("{}-{}", track.disc_number, track.track_number)
            }
            RowPosition::Track { multi_disc: false } => track.track_number.to_string(),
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
    /// D-11: this row's track is the one currently loaded in the player — the title and
    /// the number column both switch to `theme.accent`, the number replaced by a small
    /// "now playing" icon. Set by the caller (never looked up here) so a track that
    /// happens to repeat elsewhere in one list — the queue's own context/user-queue
    /// sections, which already carry a dedicated "Now playing" row — is not also marked.
    pub(crate) playing: bool,
    pub(crate) position: RowPosition,
    /// How many characters the longest number in this row's list has: sizes the number
    /// column (see [`number_chars`]). Every row of one list must pass the same value.
    pub(crate) number_chars: usize,
    /// Set by the playlist page only: this row's own playlist and its fetch position
    /// (`Track::meta::playlist_position`, never the row's index on screen — see that
    /// field's doc, D-1). Adds "Remove from playlist" to the row's menu when present.
    pub(crate) remove_from_playlist: Option<(PlaylistId, usize)>,
}

impl TrackRowOptions {
    /// Defaults the row's position to its 1-based index in `tracks` — the right
    /// default for every page-level caller except the album page, which overrides
    /// `position` to `RowPosition::Track` after calling this.
    pub(crate) fn play_from(
        track: &Track,
        tracks: Vec<Track>,
        index: usize,
        context: PlayContext,
        context_title: impl Into<String>,
    ) -> Self {
        let tracks_len = tracks.len();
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
            playing: false,
            position: RowPosition::Index(index + 1),
            number_chars: number_chars(tracks_len),
            remove_from_playlist: None,
        }
    }
}

/// The fewest characters a number column is sized for: lists of up to 999 rows look as they
/// always did.
pub(crate) const MIN_NUMBER_CHARS: usize = 3;

/// The column width, in characters, for a list of `count` rows numbered 1..=`count`.
pub(crate) fn number_chars(count: usize) -> usize {
    (count.max(1).ilog10() as usize + 1).max(MIN_NUMBER_CHARS)
}

/// The width of a number column `chars` characters wide.
fn number_column_width(theme: &Theme, chars: usize) -> gpui::Pixels {
    theme.row_number_width
        + theme.row_number_extra_char_width * chars.saturating_sub(MIN_NUMBER_CHARS) as f32
}

impl AppShell {
    /// A single clickable track row. Clicking it loads `tracks` into the player, starting at
    /// `index`, so Next/Previous move through the same list the row came from. `context`/
    /// `context_title` are what that queue is being started from (album/playlist/search/...)
    /// and its display name, passed straight through to `Player::load_queue`.
    /// `current_track_id` marks this row as the one playing (D-11) when it matches `track`'s
    /// own id — pass the player's current track id once per list, not re-fetched per row.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn track_row(
        &mut self,
        theme: &Theme,
        track: &Track,
        tracks: Vec<Track>,
        index: usize,
        context: PlayContext,
        context_title: String,
        current_track_id: Option<&TrackId>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let playing = current_track_id == Some(&track.id);
        self.track_row_with(
            theme,
            track,
            TrackRowOptions {
                playing,
                ..TrackRowOptions::play_from(track, tracks, index, context, context_title)
            },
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
            playing,
            position,
            number_chars,
            remove_from_playlist,
        } = options;
        let position_label = position.label(track);
        let cover = self.cover(
            theme,
            track.id.as_str(),
            track.cover.as_ref(),
            theme.small_cover_size,
            cx,
        );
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
        let favorite = self.favorite_track_button(theme, &track.id, &track.title, &key, cx);
        let target = match remove_from_playlist {
            Some((playlist, position)) => MenuTarget::PlaylistTrack {
                playlist,
                position,
                track: track.clone(),
            },
            None => MenuTarget::Track(track.clone()),
        };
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
                    .w(number_column_width(theme, number_chars))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_end()
                    .when(playing, |column| {
                        column.child(icon(IconName::AudioWaveform, theme.icon_size, theme.accent))
                    })
                    .when(!playing, |column| {
                        column
                            .whitespace_nowrap()
                            .text_right()
                            .numeric()
                            .text_color(theme.text_muted)
                            .child(position_label)
                    }),
            )
            .child(cover)
            .child(
                // `min_w(0)` on every level here (this column, each of its two rows, and
                // the title text itself) is what lets the title/artist shrink instead of
                // the row's fixed-width trailing columns (favorite/quality/duration/
                // buttons/menu) getting pushed past the content area's right edge — see
                // `content_area` in `app.rs` for the matching fix one level up.
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(track_title_line(
                        theme,
                        track.title.clone().into(),
                        track.explicit,
                        track.ai,
                        playing,
                        &key,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .min_w(px(0.0))
                            .overflow_hidden()
                            .gap(theme.gap_small)
                            .child(artist)
                            .when_some(album, |row, album| {
                                row.child(
                                    div().text_color(theme.text_muted).type_caption().child("·"),
                                )
                                .child(album)
                            }),
                    ),
            )
            .child(
                div()
                    .w(theme.row_favorite_width)
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(favorite),
            )
            .child(
                div()
                    .w(theme.row_quality_width)
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(quality_badge(theme, track.quality.badge_label())),
            )
            .child(
                div()
                    .w(theme.row_duration_width)
                    .flex_shrink_0()
                    .text_right()
                    .numeric()
                    .text_color(theme.text_muted)
                    .child(track.duration.to_string()),
            )
            .children(trailing)
            .child(
                div()
                    .w(theme.row_icon_button_width)
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(menu),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_menu(right_click_target.clone(), event.position, window, cx);
                }),
            )
    }
}

#[cfg(test)]
mod tests {
    use app_core::{AlbumId, ArtistId, Quality, TrackDuration, TrackId};

    use super::*;

    #[test]
    fn a_number_column_never_shrinks_below_three_characters() {
        for count in [0, 1, 9, 99, 999] {
            assert_eq!(number_chars(count), 3, "{count} rows");
        }
    }

    #[test]
    fn a_number_column_grows_one_character_per_digit_of_the_list_size() {
        assert_eq!(number_chars(1_000), 4);
        assert_eq!(number_chars(1_144), 4);
        assert_eq!(number_chars(9_999), 4);
        assert_eq!(number_chars(10_000), 5);
        assert_eq!(number_chars(123_456), 6);
        assert_eq!(number_chars(usize::MAX), 20);
    }

    fn track(track_number: u32, disc_number: u32) -> Track {
        Track {
            meta: Default::default(),
            id: TrackId::new("track-1"),
            title: "A Track".to_string(),
            artist_id: ArtistId::new("artist-1"),
            artist_name: "An Artist".to_string(),
            album_id: AlbumId::new("album-1"),
            album_title: "An Album".to_string(),
            track_number,
            disc_number,
            duration: TrackDuration::from_secs(200),
            quality: Quality::Lossless,
            explicit: false,
            ai: false,
            cover: None,
        }
    }

    #[test]
    fn a_single_disc_album_shows_only_the_track_number() {
        let position = RowPosition::Track { multi_disc: false };
        assert_eq!(position.label(&track(7, 1)), "7");
    }

    #[test]
    fn a_multi_disc_album_prefixes_the_disc_number() {
        let position = RowPosition::Track { multi_disc: true };
        assert_eq!(position.label(&track(3, 2)), "2-3");
    }

    #[test]
    fn a_list_position_ignores_the_track_s_own_album_number() {
        let position = RowPosition::Index(11);
        // The track claims to be album track 1 of disc 1 — the list position (11)
        // must win, since this is what a playlist/search/queue row shows.
        assert_eq!(position.label(&track(1, 1)), "11");
    }
}
