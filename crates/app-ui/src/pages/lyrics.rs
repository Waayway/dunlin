use std::time::Instant;

use app_core::{Lyrics, Track, TrackDuration};
use gpui::component::scroll::Scrollbar;
use gpui::{
    AnyElement, Context, IntoElement, SharedString, Styled, Window, div, point, prelude::*, px,
};

use crate::app::AppShell;
use crate::components::status::{empty_line, loading_line, retry_block};
use crate::loadable::Loadable;
use crate::lyrics_scroll::{self, Line, Viewport};
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

impl AppShell {
    /// The lyrics panel: the current track's lyrics, filling the content area.
    ///
    /// For a synced lyric the line that is current at `PlayerState.position` is
    /// highlighted and scrolled to the middle of the view with a smooth ease, clicking a
    /// line seeks to its timestamp, and auto-scrolling steps aside for a few seconds
    /// after the user scrolls by hand. A plain lyric just scrolls normally.
    pub(crate) fn render_lyrics(
        &mut self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let Some(track) = self.latest_player_state.current_track().cloned() else {
            // Nothing to look lyrics up for; don't request any, and don't keep a stale
            // previous track's lyrics on screen.
            self.lyrics_for = None;
            self.lyrics = Loadable::NotRequested;
            return self.lyrics_frame(
                theme,
                None,
                empty_line(theme, "Nothing playing. Start a track to see its lyrics.")
                    .into_any_element(),
            );
        };
        self.ensure_lyrics_loaded(&track, cx);

        let body = match self.lyrics.clone() {
            Loadable::NotRequested | Loadable::Loading => loading_line(theme).into_any_element(),
            Loadable::Failed { message } => retry_block(
                theme,
                &message,
                "retry-lyrics",
                cx.listener(|this, _, _, cx| {
                    this.lyrics = Loadable::NotRequested;
                    cx.notify();
                }),
            )
            .into_any_element(),
            Loadable::Ready(None) => {
                empty_line(theme, "No lyrics for this track").into_any_element()
            }
            Loadable::Ready(Some(lyrics)) if lyrics.is_empty() => {
                empty_line(theme, "No lyrics for this track").into_any_element()
            }
            Loadable::Ready(Some(lyrics)) => {
                let position = self.latest_player_state.position;
                self.lyrics_lines(theme, &lyrics, position, window, cx)
            }
        };
        let provider = match &self.lyrics {
            Loadable::Ready(Some(lyrics)) => lyrics.provider.clone(),
            _ => None,
        };
        self.lyrics_frame(theme, Some((track, provider)), body)
    }

    /// The header (what is playing, who supplies the lyrics) plus whatever body state
    /// the `Loadable` is in, so every state is framed the same way.
    fn lyrics_frame(
        &mut self,
        theme: &Theme,
        track: Option<(Track, Option<String>)>,
        body: AnyElement,
    ) -> impl IntoElement + use<> {
        // `min_w(0)` + `.truncate()` on both this column and its two lines: without
        // them a long title overflows the header instead of shrinking to fit — not
        // visible in the full-width Lyrics route (3c), but real once the Now Playing
        // view (6f) reuses this panel in a narrower side-by-side column.
        let header = track.map(|(track, provider)| {
            div()
                .min_w(px(0.0))
                .flex_1()
                .flex()
                .flex_col()
                .child(
                    div()
                        .min_w(px(0.0))
                        .truncate()
                        .text_color(theme.text)
                        .child(track.title.clone()),
                )
                .child(
                    div()
                        .min_w(px(0.0))
                        .truncate()
                        .text_color(theme.text_muted)
                        .child(match provider {
                            Some(provider) => {
                                format!("{} · lyrics by {provider}", track.artist_name)
                            }
                            None => track.artist_name.clone(),
                        }),
                )
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(theme.gap)
                    .px(theme.page_padding)
                    .py(theme.gap)
                    .border_b_1()
                    .border_color(theme.border)
                    .child(div().flex_shrink_0().text_color(theme.text).child("Lyrics"))
                    .children(header),
            )
            .child(div().flex_1().min_h(px(0.0)).child(body))
    }

    /// Loads the lyrics for `track` the first time this panel renders for it, and again
    /// whenever the playing track changes under it (the same lazy
    /// `Loadable::NotRequested` check every other page uses, keyed by track id so a
    /// track change invalidates it).
    fn ensure_lyrics_loaded(&mut self, track: &Track, cx: &mut Context<Self>) {
        let same_track = self.lyrics_for.as_ref() == Some(&track.id);
        if same_track && !matches!(self.lyrics, Loadable::NotRequested) {
            return;
        }
        if !same_track {
            self.reset_lyrics_scroll();
        }
        self.lyrics_for = Some(track.id.clone());
        self.lyrics = Loadable::Loading;
        let provider = self.services.lyrics.clone();
        let id = track.id.clone();
        self.load(
            cx,
            async move { provider.lyrics(id).await },
            |shell, loaded| {
                shell.lyrics = loaded;
            },
        );
    }

    fn reset_lyrics_scroll(&mut self) {
        self.lyrics_offset = 0.0;
        self.lyrics_manual_until = None;
        self.lyrics_scroll.set_offset(point(px(0.0), px(0.0)));
    }

    /// The scrolling list of lines. The lines are *direct* children of the scrolling
    /// element, with a blank spacer at each end, because `ScrollHandle::bounds_for_item`
    /// only knows about direct children — that is how the auto-scroll finds out where
    /// the current line ended up. Hence the `+ 1` when asking for a line's bounds.
    fn lyrics_lines(
        &mut self,
        theme: &Theme,
        lyrics: &Lyrics,
        position: TrackDuration,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let current = lyrics.current_line(position.as_std());
        if lyrics.synced {
            self.follow_current_line(current, window, cx);
        }

        let mut children: Vec<AnyElement> = Vec::new();
        // `flex_shrink_0`, here and on every line: without it the flex column squeezes
        // its children down to fit the viewport instead of overflowing it, which leaves
        // almost nothing to scroll — and so nothing for the auto-scroll to do.
        children.push(
            div()
                .h(theme.lyrics_edge_pad)
                .flex_shrink_0()
                .into_any_element(),
        );
        for (index, line) in lyrics.lines.iter().enumerate() {
            children.push(self.lyric_line(theme, index, line, current == Some(index), cx));
        }
        // `flex_shrink_0`, here and on every line: without it the flex column squeezes
        // its children down to fit the viewport instead of overflowing it, which leaves
        // almost nothing to scroll — and so nothing for the auto-scroll to do.
        children.push(
            div()
                .h(theme.lyrics_edge_pad)
                .flex_shrink_0()
                .into_any_element(),
        );

        // Not `.overflow_y_scrollbar()`: that convenience creates its own internal
        // scroll handle, but the auto-scroll ease above needs direct control of
        // `self.lyrics_scroll` (it reads and sets its offset every frame it is
        // running), so the scrollbar is this lower-level overlay on that same handle
        // instead, the same shape `.overflow_y_scrollbar()` builds internally.
        div()
            .relative()
            .size_full()
            .child(
                div()
                    .id("lyrics-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.lyrics_scroll)
                    // Any wheel event is the user taking over: auto-scroll stays out of
                    // the way until the pause expires (gpui does the actual scrolling
                    // itself — this only records that it happened).
                    .on_scroll(cx.listener(|this, _event, _window, cx| {
                        this.lyrics_manual_until =
                            Some(Instant::now() + lyrics_scroll::MANUAL_PAUSE);
                        cx.notify();
                    }))
                    .px(theme.page_padding)
                    .flex()
                    .flex_col()
                    .gap(theme.lyrics_line_gap)
                    .children(children),
            )
            .child(
                div().absolute().inset_0().child(
                    Scrollbar::vertical(&self.lyrics_scroll)
                        .id("lyrics-scrollbar")
                        .viewport_from_layout(),
                ),
            )
            .into_any_element()
    }

    fn lyric_line(
        &mut self,
        theme: &Theme,
        index: usize,
        line: &app_core::LyricLine,
        is_current: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let text = if line.text.is_empty() {
            // A stamped line with no words is an instrumental gap; give it something to
            // occupy its height so the spacing between verses survives.
            SharedString::from("♪")
        } else {
            SharedString::from(line.text.clone())
        };
        let row = div()
            .id(SharedString::from(format!("lyric-{index}")))
            .flex_shrink_0()
            .text_color(if is_current {
                theme.text
            } else {
                theme.text_muted
            })
            .when(is_current, |row| row.type_lyrics_active())
            .when(!is_current, |row| row.type_lyrics_inactive())
            .child(text);

        match line.time {
            Some(time) => row
                .cursor_pointer()
                .hover(|row| row.text_color(theme.text))
                .on_click(cx.listener(move |this, _event, _window, cx| {
                    this.dispatch_seek_to(TrackDuration::from(time), cx);
                }))
                .into_any_element(),
            None => row.into_any_element(),
        }
    }

    /// Keeps the current line in the middle of the view, easing one frame per render and
    /// asking for the next frame until it has arrived.
    ///
    /// While the user's manual-scroll pause is running this only *follows* wherever they
    /// scrolled to, so that when the pause expires the ease resumes from what is on
    /// screen rather than snapping back from a stale offset.
    fn follow_current_line(
        &mut self,
        current: Option<usize>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(until) = self.lyrics_manual_until {
            if Instant::now() < until {
                self.lyrics_offset = self.lyrics_scroll.offset().y.as_f32();
                // One frame per ~second is enough to notice the pause expiring, and the
                // player's own position updates already notify about this often.
                window.request_animation_frame();
                return;
            }
            self.lyrics_manual_until = None;
        }

        let Some(index) = current else {
            return;
        };
        let view = self.lyrics_scroll.bounds();
        let item = self.lyrics_scroll.bounds_for_item(index + 1);
        let (Some(item), true) = (item, view.size.height > px(0.0)) else {
            // Nothing has been laid out yet (the first frame this panel renders), so
            // there is nothing to measure against: come back next frame.
            window.request_animation_frame();
            return;
        };

        let target = lyrics_scroll::centered_offset(
            Viewport {
                top: view.origin.y.as_f32(),
                height: view.size.height.as_f32(),
                max_scroll: self.lyrics_scroll.max_offset().y.as_f32(),
            },
            Line {
                top: item.origin.y.as_f32(),
                height: item.size.height.as_f32(),
            },
        );
        let step = if cx.reduce_motion() {
            lyrics_scroll::jump_to(target)
        } else {
            lyrics_scroll::ease_towards(self.lyrics_offset, target)
        };
        self.lyrics_offset = step.offset;
        self.lyrics_scroll
            .set_offset(point(px(0.0), px(step.offset)));
        if !step.settled {
            window.request_animation_frame();
        }
    }

    /// The "Lyrics" button and the `L` shortcut: open the panel, or leave it again if it
    /// is already open (`Back`, so it does not pile up history entries).
    pub(crate) fn toggle_lyrics(&mut self, cx: &mut Context<Self>) {
        if matches!(self.route(), crate::nav::Route::Lyrics) {
            self.navigate(crate::nav::NavAction::Back, cx);
        } else {
            self.navigate(crate::nav::NavAction::GoLyrics, cx);
        }
    }
}
