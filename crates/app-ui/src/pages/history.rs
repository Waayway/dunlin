use app_core::{PlayContext, RecentPlays, RecordedPlay, TopArtist, TopTrack};
use gpui::component::input::Input;
use gpui::{AnyElement, Context, IntoElement, SharedString, Styled, div, prelude::*, px};

use crate::app::AppShell;
use crate::components::status::{empty_line, loading_line, retry_block};
use crate::history_state::{self, HistoryTab, HistoryTop};
use crate::loadable::Loadable;
use crate::nav::NavAction;
use crate::theme::Theme;

impl AppShell {
    /// The local play history: "Recently played" with a text filter and paging, or
    /// "Most played" over the last 30 days (top tracks and top artists).
    pub(crate) fn render_history(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        self.ensure_history_loaded(cx);
        let tab = self.history_tab;
        let body = match tab {
            HistoryTab::Recent => self.recent_body(theme, cx),
            HistoryTab::MostPlayed => self.most_played_body(theme, cx),
        };

        div()
            .flex()
            .flex_col()
            .gap(theme.gap)
            .p(theme.padding)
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
                            .child(div().text_color(theme.text).child("History"))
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
                    .child(self.clear_history_button(theme, cx)),
            )
            .child(body)
    }

    fn recent_body(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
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
            Loadable::Ready(plays) if plays.is_empty() => empty_line(
                theme,
                "Nothing here yet. Tracks show up once you have listened to them.",
            )
            .into_any_element(),
            Loadable::Ready(plays) => {
                let mut children: Vec<AnyElement> = plays
                    .iter()
                    .map(|recorded| self.history_row(theme, recorded, cx))
                    .collect();
                children.push(self.history_paging(theme, plays.len(), cx));
                div()
                    .flex()
                    .flex_col()
                    .gap(theme.gap_small)
                    .children(children)
                    .into_any_element()
            }
        };

        div()
            .flex()
            .flex_col()
            .gap(theme.gap)
            .child(input)
            .child(rows)
            .into_any_element()
    }

    /// One recently-played row: cover, what it was, when, and a delete button. Not the
    /// shared `track_row`: a play is a different thing from a queue entry (it carries a
    /// time and a listened duration, and its only action is "play it again"), so the two
    /// have no columns in common past the cover.
    fn history_row(
        &mut self,
        theme: &Theme,
        recorded: &RecordedPlay,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let play = recorded.play.clone();
        let id = recorded.id;
        let cover = self.cover(
            theme,
            play.track.as_str(),
            play.cover.as_ref(),
            theme.row_height,
            cx,
        );
        let when = history_state::relative_time(self.now_unix(), play.played_at);
        let detail = format!(
            "{} · {} · listened {}",
            play.album_title,
            when,
            history_state::listened_label(play.listened_secs)
        );
        let replay = play.clone();
        div()
            .id(SharedString::from(format!("history-{id}")))
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap)
            .px(theme.gap_small)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .hover(|row| row.bg(theme.surface_hover))
            // A replay starts a one-track queue with no context: it was not started from
            // an album or a playlist, it was started from a history row.
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.play_track_now(vec![replay.to_track()], 0, PlayContext::None, "", cx);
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
                            .truncate()
                            .child(play.title.clone()),
                    )
                    .child(
                        div()
                            .text_color(theme.text_muted)
                            .truncate()
                            .child(play.artist_name),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_color(theme.text_muted)
                    .child(detail),
            )
            .child(self.history_delete_button(theme, id, cx))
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
            Loadable::Ready(top) => self.top_lists(theme, &top, cx),
        }
    }

    fn top_lists(&mut self, theme: &Theme, top: &HistoryTop, cx: &mut Context<Self>) -> AnyElement {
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
                            .child("Top tracks · last 30 days"),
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
                            .child("Top artists · last 30 days"),
                    )
                    .children(artists),
            )
            .into_any_element()
    }

    fn top_track_row(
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
            theme.row_height,
            cx,
        );
        let album = entry.album_id.clone();
        div()
            .id(SharedString::from(format!("top-track-{}", entry.track)))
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
                this.navigate(NavAction::OpenAlbum(album.clone()), cx);
            }))
            .child(
                div()
                    .w(theme.gap)
                    .text_color(theme.text_muted)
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
                            .truncate()
                            .child(entry.title.clone()),
                    )
                    .child(
                        div()
                            .text_color(theme.text_muted)
                            .truncate()
                            .child(entry.artist_name.clone()),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_color(theme.text_muted)
                    .child(history_state::plays_label(entry.plays)),
            )
            .into_any_element()
    }

    fn top_artist_row(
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
                    .child(format!("{}", rank + 1)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .text_color(theme.text)
                    .truncate()
                    .child(entry.name.clone()),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_color(theme.text_muted)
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
