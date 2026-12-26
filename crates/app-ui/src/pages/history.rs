use app_catalog::{TrackListId, TrackListKind};
use app_core::{PlayContext, RecentPlays, RecordedPlay, TopArtist, TopTrack};
use gpui::component::input::Input;
use gpui::component::scroll::ScrollableElement;
use gpui::{
    AnyElement, Context, IntoElement, MouseButton, MouseDownEvent, SharedString, Styled, Window,
    div, prelude::*, px, size,
};

use crate::app::AppShell;
use crate::components::status::{empty_line, loading_line, retry_block};
use crate::components::track_list;
use crate::history_state::{self, HistoryTab, HistoryTop};
use crate::loadable::Loadable;
use crate::menu_state::MenuTarget;
use crate::nav::NavAction;
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

impl AppShell {
    /// The local play history: "Recently played" with a text filter and paging, or
    /// "Most played" over the last 30 days (top tracks and top artists).
    pub(crate) fn render_history(
        &mut self,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        self.ensure_history_loaded(cx);
        let tab = self.history_tab;
        let body = match tab {
            HistoryTab::Recent => self.recent_body(theme, window, cx),
            HistoryTab::MostPlayed => self.most_played_body(theme, cx),
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h(px(0.0))
            .p(theme.page_padding)
            .gap(theme.gap)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(theme.gap)
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme.gap_small)
                            .child(div().text_color(theme.text).type_title1().child("History"))
                            .child(self.history_tab_button(
                                theme,
                                "history-tab-recent",
                                "Recently played",
                                HistoryTab::Recent,
                                cx,
                            ))
                            .child(self.history_tab_button(
                                theme,
                                "history-tab-top",
                                "Most played",
                                HistoryTab::MostPlayed,
                                cx,
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme.gap_small)
                            // Only "Recently played" is a sortable list; "Most played" is
                            // a ranking, which is an order of its own.
                            .when(tab == HistoryTab::Recent, |row| {
                                row.child(self.sort_button(
                                    theme,
                                    TrackListKind::History,
                                    history_list(),
                                    cx,
                                ))
                            })
                            .child(self.clear_history_button(theme, cx)),
                    ),
            )
            .child(div().flex_1().min_h(px(0.0)).child(body))
    }

    /// The filter box stays pinned above the list (it used to scroll away with it, when
    /// the whole page was one plain scroll area) so it is always reachable while
    /// scrolling a long "Recently played" result — the rows below it are now a virtual
    /// list, which needs its own bounded viewport to size itself from, the same reason
    /// the playlist/album pages' `content_area` stopped scrolling them (see
    /// `app.rs::content_area`'s doc).
    fn recent_body(
        &mut self,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // The shared kit `Input`, the same component the search and login boxes use;
        // `ShellInputs` already wired its `Change` to re-running the query.
        let input = Input::new(&self.inputs.history_filter);

        let rows: AnyElement = match self.history_recent.clone() {
            Loadable::NotRequested | Loadable::Loading => loading_line(theme).into_any_element(),
            Loadable::Failed { message } => retry_block(
                theme,
                &message,
                "retry-history",
                cx.listener(|this, _, _, cx| {
                    this.history_recent = Loadable::NotRequested;
                    cx.notify();
                }),
            )
            .into_any_element(),
            Loadable::Ready(plays) if plays.is_empty() => {
                let filter_text = self.inputs.history_filter_text(cx);
                empty_line(theme, history_state::empty_history_message(&filter_text))
                    .into_any_element()
            }
            Loadable::Ready(plays) => {
                // Sorts the page of plays the history query returned (newest first), not
                // the whole history: paging and the text filter stay the query's job, so
                // what the sort reorders is exactly what is on screen.
                let plays = self.sorted_rows(&history_list(), plays);
                let theme = *theme;
                let count = plays.len();
                // One extra item for the trailing paging control.
                let sizes = (0..count + 1)
                    .map(|_| size(px(0.0), theme.row_height))
                    .collect();
                track_list::virtual_list(
                    SharedString::from("history-recent"),
                    sizes,
                    theme.gap_small,
                    window,
                    cx,
                    move |this, index, _window, cx| {
                        if index < count {
                            this.history_row(&theme, &plays[index], cx)
                        } else {
                            this.history_paging(&theme, count, cx).into_any_element()
                        }
                    },
                )
            }
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h(px(0.0))
            .gap(theme.gap)
            .child(input)
            .child(div().flex_1().min_h(px(0.0)).child(rows))
            .into_any_element()
    }

    /// One recently-played row: cover, what it was, when, a delete button, and now
    /// (D17) the same heart/menu/right-click/links every other track row offers. Not
    /// the shared `track_row` itself: a play carries a time and a listened duration
    /// that no other row has to show, so it is built from the same pieces rather than
    /// from that shell.
    fn history_row(
        &mut self,
        theme: &Theme,
        recorded: &RecordedPlay,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let play = recorded.play.clone();
        let id = recorded.id;
        let key = format!("history-{id}");
        let cover = self.cover(
            theme,
            play.track.as_str(),
            play.cover.as_ref(),
            theme.small_cover_size,
            cx,
        );
        let when = history_state::relative_time(self.now_unix(), play.played_at);
        let detail = format!(
            "{when} · listened {}",
            history_state::listened_label(play.listened_secs)
        );
        let artist = self.artist_link(theme, &play.artist_id, play.artist_name.clone().into(), cx);
        let album = self.album_link(theme, &play.album_id, play.album_title.clone().into(), cx);
        let favorite = self.favorite_track_button(theme, &play.track, &play.title, &key, cx);
        let track = play.to_track();
        let menu_target = MenuTarget::Track(track.clone());
        let right_click_target = menu_target.clone();
        let menu = self.menu_button(theme, menu_target, &key, cx);
        div()
            .id(SharedString::from(key))
            .h(theme.row_height)
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap)
            .px(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .hover(|row| row.bg(theme.surface_hover))
            // A replay starts a one-track queue with no context: it was not started from
            // an album or a playlist, it was started from a history row.
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.play_track_now(vec![track.clone()], 0, PlayContext::None, "", cx);
            }))
            .child(cover)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(
                        div()
                            .text_color(theme.text)
                            .type_body_strong()
                            .truncate()
                            .child(play.title.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .min_w(px(0.0))
                            .overflow_hidden()
                            .gap(theme.gap_small)
                            .child(artist)
                            .child(div().text_color(theme.text_muted).type_caption().child("·"))
                            .child(album),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_color(theme.text_muted)
                    .type_caption()
                    .numeric()
                    .child(detail),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(favorite),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(menu),
            )
            .child(self.history_delete_button(theme, id, cx))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_menu(right_click_target.clone(), event.position, window, cx);
                }),
            )
            .into_any_element()
    }

    fn most_played_body(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        match self.history_top.clone() {
            Loadable::NotRequested | Loadable::Loading => loading_line(theme).into_any_element(),
            Loadable::Failed { message } => retry_block(
                theme,
                &message,
                "retry-history-top",
                cx.listener(|this, _, _, cx| {
                    this.history_top = Loadable::NotRequested;
                    cx.notify();
                }),
            )
            .into_any_element(),
            Loadable::Ready(top) if top.is_empty() => {
                empty_line(theme, "Nothing played in the last 30 days.").into_any_element()
            }
            Loadable::Ready(top) => div()
                .size_full()
                .overflow_y_scrollbar()
                .child(self.top_lists(theme, &top, "last 30 days", cx))
                .into_any_element(),
        }
    }

    pub(crate) fn top_lists(
        &mut self,
        theme: &Theme,
        top: &HistoryTop,
        period_label: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tracks: Vec<AnyElement> = top
            .tracks
            .iter()
            .enumerate()
            .map(|(rank, entry)| self.top_track_row(theme, rank, entry, cx))
            .collect();
        let artists: Vec<AnyElement> = top
            .artists
            .iter()
            .enumerate()
            .map(|(rank, entry)| self.top_artist_row(theme, rank, entry, cx))
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(theme.gap)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme.gap_small)
                    .child(
                        div()
                            .text_color(theme.text_muted)
                            .type_title2()
                            .child(format!("Top tracks · {period_label}")),
                    )
                    .children(tracks),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme.gap_small)
                    .child(
                        div()
                            .text_color(theme.text_muted)
                            .type_title2()
                            .child(format!("Top artists · {period_label}")),
                    )
                    .children(artists),
            )
            .into_any_element()
    }

    pub(crate) fn top_track_row(
        &mut self,
        theme: &Theme,
        rank: usize,
        entry: &TopTrack,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let cover = self.cover(
            theme,
            entry.track.as_str(),
            entry.cover.as_ref(),
            theme.small_cover_size,
            cx,
        );
        let key = format!("top-track-{}", entry.track);
        let artist = self.artist_link(
            theme,
            &entry.artist_id,
            entry.artist_name.clone().into(),
            cx,
        );
        let album = self.album_link(theme, &entry.album_id, entry.album_title.clone().into(), cx);
        let favorite = self.favorite_track_button(theme, &entry.track, &entry.title, &key, cx);
        let track = entry.to_track();
        let menu_target = MenuTarget::Track(track.clone());
        let right_click_target = menu_target.clone();
        let menu = self.menu_button(theme, menu_target, &key, cx);
        div()
            .id(SharedString::from(key))
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap)
            .px(theme.gap_small)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .hover(|row| row.bg(theme.surface_hover))
            // A click plays the track, the same as every other track row in the app —
            // it used to open the album instead, which "Go to album" on the menu now
            // covers (D17).
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.play_track_now(vec![track.clone()], 0, PlayContext::None, "", cx);
            }))
            .child(
                div()
                    .w(theme.gap)
                    .text_color(theme.text_muted)
                    .type_caption()
                    .numeric()
                    .child(format!("{}", rank + 1)),
            )
            .child(cover)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(
                        div()
                            .text_color(theme.text)
                            .type_body_strong()
                            .truncate()
                            .child(entry.title.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .min_w(px(0.0))
                            .overflow_hidden()
                            .gap(theme.gap_small)
                            .child(artist)
                            .child(div().text_color(theme.text_muted).type_caption().child("·"))
                            .child(album),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(favorite),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_color(theme.text_muted)
                    .type_caption()
                    .numeric()
                    .child(history_state::plays_label(entry.plays)),
            )
            .child(
                div()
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
            .into_any_element()
    }

    pub(crate) fn top_artist_row(
        &mut self,
        theme: &Theme,
        rank: usize,
        entry: &TopArtist,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let artist = entry.artist.clone();
        div()
            .id(SharedString::from(format!("top-artist-{}", entry.artist)))
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap)
            .px(theme.gap_small)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .hover(|row| row.bg(theme.surface_hover))
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.navigate(NavAction::OpenArtist(artist.clone()), cx);
            }))
            .child(
                div()
                    .w(theme.gap)
                    .text_color(theme.text_muted)
                    .type_caption()
                    .numeric()
                    .child(format!("{}", rank + 1)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .text_color(theme.text)
                    .type_body_strong()
                    .truncate()
                    .child(entry.name.clone()),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_color(theme.text_muted)
                    .type_caption()
                    .numeric()
                    .child(history_state::plays_label(entry.plays)),
            )
            .into_any_element()
    }
}

/// Keeps `RecentPlays` construction in one place, so the page and the loader agree on
/// the page size.
pub(crate) fn recent_query(filter: &str, page: u32) -> RecentPlays {
    RecentPlays {
        filter: filter.to_string(),
        limit: history_state::PAGE_SIZE,
        offset: page * history_state::PAGE_SIZE,
    }
}

/// There is one history list, so its remembered sort has one key.
fn history_list() -> TrackListId {
    TrackListKind::History.list_id("")
}
