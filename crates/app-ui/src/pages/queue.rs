use app_core::{PlayerState, Track};
use gpui::{AnyElement, Context, IntoElement, SharedString, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::components::status::empty_line;
use crate::components::track_row::{RowPosition, TrackRowClick, TrackRowOptions};
use crate::queue_action::{QueueAction, UserQueueAction};
use crate::theme::Theme;

impl AppShell {
    /// The play queue: "Now playing" (one row), "Next in queue" (the user's manual
    /// "Play next"/"Add to queue" adds, FIFO), then "Next from <context>" (the rest of
    /// the album/playlist/etc. the queue was started from). Rows are the shared
    /// `track_row` component with a per-section 1-based position instead of the track's
    /// album track number, and the queue controls handed in as trailing elements — one
    /// track row in the app, not a copy per section.
    pub(crate) fn render_queue(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let count = self.services.player.state().remaining_count();
        let body = self.queue_contents(theme, cx);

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
                            .text_color(theme.text_muted)
                            .child(format!("{count} tracks")),
                    ),
            )
            .child(body)
    }

    /// The queue's own body — "Nothing queued" or the three sections below — with no
    /// header, so the Now Playing view's Queue tab (`pages::now_playing::right`) can
    /// show exactly this without the "Queue"/track-count heading `render_queue` adds.
    pub(crate) fn queue_contents(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let state = self.services.player.state();
        if state.current_track().is_none() {
            empty_line(
                theme,
                "Nothing queued. Play an album or playlist to fill this.",
            )
            .into_any_element()
        } else {
            self.queue_body(theme, &state, cx).into_any_element()
        }
    }

    fn queue_body(
        &mut self,
        theme: &Theme,
        state: &PlayerState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let now_playing = state
            .current_track()
            .cloned()
            .map(|track| self.now_playing_section(theme, state, &track, cx));
        let user_queue_section = self.user_queue_section(theme, state, cx);
        let context_section = self.context_queue_section(theme, state, cx);

        div()
            .flex()
            .flex_col()
            .gap(theme.gap)
            .children(now_playing)
            .child(user_queue_section)
            .children(context_section)
    }

    fn now_playing_section(
        &mut self,
        theme: &Theme,
        state: &PlayerState,
        track: &Track,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut trailing = Vec::new();
        // Removing only makes sense for a context entry: a user-queue track that is
        // actually playing is not an entry left in any list any more.
        if state.current_user_track.is_none()
            && let Some(index) = state.queue_index
        {
            trailing.push(
                self.queue_row_button(
                    theme,
                    "queue-remove-current",
                    "✕",
                    QueueButtonAction::Context(QueueAction::Remove(index)),
                    cx,
                )
                .into_any_element(),
            );
        }
        let row = self.track_row_with(
            theme,
            track,
            TrackRowOptions {
                key: "now-playing".to_string(),
                click: TrackRowClick::JumpInQueue(state.queue_index.unwrap_or(0)),
                trailing,
                highlight: true,
                position: RowPosition::Index(1),
            },
            cx,
        );
        div()
            .flex()
            .flex_col()
            .gap(theme.gap_small)
            .child(div().text_color(theme.text_muted).child("Now playing"))
            .child(row)
    }

    /// "Next in queue": the user's manual adds, always rendered (unlike the context
    /// section) so its empty-state hint has somewhere to live.
    fn user_queue_section(
        &mut self,
        theme: &Theme,
        state: &PlayerState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let clear = (!state.user_queue.is_empty()).then(|| {
            self.queue_button(
                theme,
                "user-queue-clear",
                "Clear",
                QueueButtonAction::User(UserQueueAction::Clear),
                cx,
            )
        });
        let body: AnyElement = if state.user_queue.is_empty() {
            empty_line(theme, "Use \"Add to queue\" on any track.").into_any_element()
        } else {
            let last = state.user_queue.len() - 1;
            let mut rows = Vec::new();
            for (index, track) in state.user_queue.iter().enumerate() {
                let mut trailing = Vec::new();
                if index > 0 {
                    trailing.push(
                        self.queue_row_button(
                            theme,
                            &format!("user-queue-up-{index}"),
                            "↑",
                            QueueButtonAction::User(UserQueueAction::MoveUp(index)),
                            cx,
                        )
                        .into_any_element(),
                    );
                }
                if index < last {
                    trailing.push(
                        self.queue_row_button(
                            theme,
                            &format!("user-queue-down-{index}"),
                            "↓",
                            QueueButtonAction::User(UserQueueAction::MoveDown(index)),
                            cx,
                        )
                        .into_any_element(),
                    );
                }
                trailing.push(
                    self.queue_row_button(
                        theme,
                        &format!("user-queue-remove-{index}"),
                        "✕",
                        QueueButtonAction::User(UserQueueAction::Remove(index)),
                        cx,
                    )
                    .into_any_element(),
                );
                rows.push(self.track_row_with(
                    theme,
                    track,
                    TrackRowOptions {
                        key: format!("user-queue-{index}-{}", track.id),
                        click: TrackRowClick::JumpInUserQueue(index),
                        trailing,
                        highlight: false,
                        position: RowPosition::Index(index + 1),
                    },
                    cx,
                ));
            }
            div()
                .flex()
                .flex_col()
                .gap(theme.gap_small)
                .children(rows)
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .gap(theme.gap_small)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(theme.gap)
                    .child(div().text_color(theme.text_muted).child("Next in queue"))
                    .children(clear),
            )
            .child(body)
    }

    /// "Next from <context title>": the rest of the context (not shown at all once it
    /// has nothing left — there is no "up next from nothing" to render).
    fn context_queue_section(
        &mut self,
        theme: &Theme,
        state: &PlayerState,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let split = state.queue_index.map_or(0, |index| index + 1);
        if split >= state.queue.len() {
            return None;
        }
        let entries: Vec<(usize, Track)> = state.queue[split..]
            .iter()
            .cloned()
            .enumerate()
            .map(|(offset, track)| (split + offset, track))
            .collect();
        let last = entries.len() - 1;
        let title = state
            .context_title
            .clone()
            .unwrap_or_else(|| "this queue".to_string());
        let heading = if state.shuffle {
            format!("Next from {title} (shuffled)")
        } else {
            format!("Next from {title}")
        };

        let mut rows = Vec::new();
        for (position, (index, track)) in entries.into_iter().enumerate() {
            let mut trailing = Vec::new();
            if position > 0 {
                trailing.push(
                    self.queue_row_button(
                        theme,
                        &format!("queue-up-{index}"),
                        "↑",
                        QueueButtonAction::Context(QueueAction::MoveUp(index)),
                        cx,
                    )
                    .into_any_element(),
                );
            }
            if position < last {
                trailing.push(
                    self.queue_row_button(
                        theme,
                        &format!("queue-down-{index}"),
                        "↓",
                        QueueButtonAction::Context(QueueAction::MoveDown(index)),
                        cx,
                    )
                    .into_any_element(),
                );
            }
            trailing.push(
                self.queue_row_button(
                    theme,
                    &format!("queue-remove-{index}"),
                    "✕",
                    QueueButtonAction::Context(QueueAction::Remove(index)),
                    cx,
                )
                .into_any_element(),
            );
            rows.push(self.track_row_with(
                theme,
                &track,
                TrackRowOptions {
                    // The same track can sit in the context twice, so the row key has
                    // to carry the position, not just the track id.
                    key: format!("queue-{index}-{}", track.id),
                    click: TrackRowClick::JumpInQueue(index),
                    trailing,
                    highlight: false,
                    position: RowPosition::Index(position + 1),
                },
                cx,
            ));
        }

        Some(
            div()
                .flex()
                .flex_col()
                .gap(theme.gap_small)
                .child(div().text_color(theme.text_muted).child(heading))
                .children(rows),
        )
    }

    /// One small queue control (move, remove, clear), all dispatching through the same
    /// non-blocking background path the player bar's buttons use.
    fn queue_button(
        &mut self,
        theme: &Theme,
        id: &str,
        label: &'static str,
        action: QueueButtonAction,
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
                match action {
                    QueueButtonAction::Context(action) => this.dispatch_queue_action(action, cx),
                    QueueButtonAction::User(action) => this.dispatch_user_queue_action(action, cx),
                }
            }))
            .child(label)
    }

    /// `queue_button` in a fixed `row_icon_button_width` slot, centred — every
    /// move/remove control used as a track row's trailing element (never "Clear",
    /// which stays its own auto-width section-header button), so a row with one
    /// trailing button and a row with three never put the row's own menu button at a
    /// different x than its neighbours.
    fn queue_row_button(
        &mut self,
        theme: &Theme,
        id: &str,
        label: &'static str,
        action: QueueButtonAction,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .w(theme.row_icon_button_width)
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .child(self.queue_button(theme, id, label, action, cx))
    }
}

/// Lets `queue_button` take either section's action type without two near-identical
/// methods.
enum QueueButtonAction {
    Context(QueueAction),
    User(UserQueueAction),
}

impl From<QueueAction> for QueueButtonAction {
    fn from(action: QueueAction) -> Self {
        Self::Context(action)
    }
}

impl From<UserQueueAction> for QueueButtonAction {
    fn from(action: UserQueueAction) -> Self {
        Self::User(action)
    }
}
