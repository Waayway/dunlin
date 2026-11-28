use app_core::{PlayerState, Track};
use gpui::{AnyElement, Context, IntoElement, SharedString, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::components::status::empty_line;
use crate::components::track_row::{TrackRowClick, TrackRowOptions};
use crate::queue_action::QueueAction;
use crate::theme::Theme;

impl AppShell {
    /// The play queue: what is playing on top, then "up next" with per-row move up/down
    /// and remove buttons. Rows are the shared `track_row` component with a different
    /// click action (jump within the queue instead of starting a new one) and the queue
    /// controls handed in as trailing elements, so there is one track row in the app.
    pub(crate) fn render_queue(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let state = self.services.player.state();
        let has_up_next = state
            .queue_index
            .is_some_and(|index| index + 1 < state.queue.len());
        let count = state.queue.len();
        let body: AnyElement = if state.queue.is_empty() {
            empty_line(
                theme,
                "Nothing queued. Play an album or playlist to fill this.",
            )
            .into_any_element()
        } else {
            self.queue_body(theme, &state, cx).into_any_element()
        };
        let clear = has_up_next.then(|| {
            self.queue_button(
                theme,
                "queue-clear",
                "Clear up next",
                QueueAction::ClearAfterCurrent,
                cx,
            )
        });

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
                    .child(div().text_color(theme.text).child("Queue"))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme.gap_small)
                            .child(
                                div()
                                    .text_color(theme.text_muted)
                                    .child(format!("{count} tracks")),
                            )
                            .children(clear),
                    ),
            )
            .child(body)
    }

    fn queue_body(
        &mut self,
        theme: &Theme,
        state: &PlayerState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let entries: Vec<(usize, Track)> = state.queue.iter().cloned().enumerate().collect();
        let split = state.queue_index.map_or(0, |index| index + 1);
        let (playing, up_next) = entries.split_at(split.min(entries.len()));

        let now_playing = (!playing.is_empty())
            .then(|| self.queue_section(theme, "Now playing", playing.to_vec(), true, cx));
        let next = (!up_next.is_empty())
            .then(|| self.queue_section(theme, "Up next", up_next.to_vec(), false, cx));

        div()
            .flex()
            .flex_col()
            .gap(theme.gap)
            .children(now_playing)
            .children(next)
    }

    fn queue_section(
        &mut self,
        theme: &Theme,
        title: &'static str,
        entries: Vec<(usize, Track)>,
        playing: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut rows = Vec::new();
        for (index, track) in entries {
            let mut trailing = Vec::new();
            if !playing {
                trailing.push(
                    self.queue_button(
                        theme,
                        &format!("queue-up-{index}"),
                        "↑",
                        QueueAction::MoveUp(index),
                        cx,
                    )
                    .into_any_element(),
                );
                trailing.push(
                    self.queue_button(
                        theme,
                        &format!("queue-down-{index}"),
                        "↓",
                        QueueAction::MoveDown(index),
                        cx,
                    )
                    .into_any_element(),
                );
            }
            trailing.push(
                self.queue_button(
                    theme,
                    &format!("queue-remove-{index}"),
                    "✕",
                    QueueAction::Remove(index),
                    cx,
                )
                .into_any_element(),
            );
            rows.push(self.track_row_with(
                theme,
                &track,
                TrackRowOptions {
                    // The same track can sit in the queue twice, so the row key has to
                    // carry the position, not just the track id.
                    key: format!("queue-{index}-{}", track.id),
                    click: TrackRowClick::JumpInQueue(index),
                    trailing,
                    highlight: playing,
                },
                cx,
            ));
        }

        div()
            .flex()
            .flex_col()
            .gap(theme.gap_small)
            .child(div().text_color(theme.text_muted).child(title))
            .children(rows)
    }

    /// One small queue control (move, remove, clear), all dispatching through the same
    /// non-blocking background path the player bar's buttons use.
    fn queue_button(
        &mut self,
        theme: &Theme,
        id: &str,
        label: &'static str,
        action: QueueAction,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id(SharedString::from(id.to_string()))
            .px(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .bg(theme.surface_active)
            .text_color(theme.text)
            .hover(|row| row.bg(theme.surface_hover))
            .on_click(cx.listener(move |this, _event, _window, cx| {
                // Without this the row underneath would also fire and jump the queue.
                cx.stop_propagation();
                this.dispatch_queue_action(action, cx);
            }))
            .child(label)
    }
}
