use std::cell::Cell;
use std::rc::Rc;

use app_core::{PlaybackStatus, RepeatMode};
use gpui::{
    Bounds, Context, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels,
    SharedString, Styled, canvas, div, prelude::*, px, relative,
};

use crate::app::AppShell;
use crate::components::badges::quality_badge;
use crate::nav::{NavAction, Route};
use crate::player_bar_state::{self, PlayerBarAction};
use crate::theme::Theme;

/// Where within a bar's own width (0.0 to 1.0) a point at `x` falls, clamped — the shared
/// math behind both the seek bar and the volume control, which only differ in what they
/// do with the resulting fraction.
fn fraction_from_x(bounds: Bounds<Pixels>, x: Pixels) -> f32 {
    if bounds.size.width <= px(0.0) {
        return 0.0;
    }
    ((x - bounds.origin.x) / bounds.size.width).clamp(0.0, 1.0)
}

impl AppShell {
    pub(crate) fn render_player_bar(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let state = self.services.player.state();
        let status = state.status;
        let vm = player_bar_state::view_model(&state);
        let cover_seed = if vm.has_track {
            vm.title.clone()
        } else {
            "placeholder".to_string()
        };
        // The same `Cover` component every track row/card uses — real art once cached,
        // the usual gradient placeholder until then or with nothing playing.
        let cover = self.cover(theme, &cover_seed, vm.cover.as_ref(), px(56.0), cx);
        let visible_error = vm
            .error
            .as_ref()
            .filter(|message| Some(*message) != self.player_error_dismissed.as_ref())
            .cloned();

        div()
            .flex()
            .flex_col()
            .w_full()
            .bg(theme.surface)
            .border_t_1()
            .border_color(theme.border)
            .when_some(visible_error, |column, message| {
                column.child(self.player_error_line(theme, message, cx))
            })
            .child(
                div()
                    .h(theme.player_bar_height)
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme.gap)
                    .px(theme.padding)
                    .child(cover)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            // A maximum, not a fixed width: with the mode buttons and the
                            // volume control also on this row, a fixed width here left the
                            // seek bar too short to aim at. The title gives way first, the
                            // seek bar keeps its own `min_w` below. Narrowed from 180 so the
                            // whole bar still fits a 900px window alongside everything to
                            // its right, down to the real minimum a title needs to stay
                            // legible rather than a single truncated word.
                            .max_w(px(140.0))
                            .overflow_hidden()
                            .child(div().text_color(theme.text).child(vm.title.clone()))
                            .child(div().text_color(theme.text_muted).child(vm.artist.clone())),
                    )
                    .child(self.transport_controls(theme, status, cx))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            // Narrowed from 260: still wide enough to aim at and drag, but
                            // 260 alone (plus the title, transport, badge, mode and volume
                            // controls either side of it) could not fit in a 900px window.
                            .min_w(px(160.0))
                            .items_center()
                            .gap(theme.gap_small)
                            .child(
                                div()
                                    .text_color(theme.text_muted)
                                    .child(vm.position_label.clone()),
                            )
                            .child(self.seek_bar(theme, vm.progress_fraction, cx))
                            .child(
                                div()
                                    .text_color(theme.text_muted)
                                    .child(vm.duration_label.clone()),
                            ),
                    )
                    .when(vm.buffering, |row| row.child(buffering_indicator(theme)))
                    .child(quality_badge(theme, vm.quality_label.clone()))
                    .child(self.mode_controls(theme, vm.shuffle, vm.repeat, vm.queue_length, cx))
                    .child(self.volume_control(theme, vm.volume_percent, cx)),
            )
    }

    fn player_error_line(
        &mut self,
        theme: &Theme,
        message: String,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(theme.gap)
            .px(theme.padding)
            .py(theme.gap_small)
            .bg(theme.surface_active)
            .text_color(theme.danger)
            .child(format!("Error: {message}"))
            .child(
                div()
                    .id("player-error-dismiss")
                    .cursor_pointer()
                    .text_color(theme.text_muted)
                    .hover(|row| row.text_color(theme.text))
                    .on_click(cx.listener(|this, _event, _window, cx| {
                        this.dismiss_player_error(cx);
                    }))
                    .child("Dismiss"),
            )
    }

    /// A click-and-drag seek bar: a transparent `canvas` child records this element's own
    /// bounds on every layout (gpui gives mouse positions in window coordinates, not
    /// element-local ones, so there is no other way to turn a click into a fraction of
    /// this bar's width), shared with the mouse handlers through an `Rc<Cell<_>>`.
    fn seek_bar(
        &mut self,
        theme: &Theme,
        fraction: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let bounds_cell: Rc<Cell<Bounds<Pixels>>> = Rc::new(Cell::new(Bounds::default()));
        let track_bounds = bounds_cell.clone();
        let click_bounds = bounds_cell.clone();
        let drag_bounds = bounds_cell;

        div()
            .id("seek-bar")
            .relative()
            .flex_1()
            .h(px(4.0))
            .rounded(theme.radius_small)
            .bg(theme.border)
            .cursor_pointer()
            .child(
                canvas(
                    move |bounds, _window, _cx| track_bounds.set(bounds),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(
                div()
                    .h_full()
                    .rounded(theme.radius_small)
                    .bg(theme.accent)
                    .w(relative(fraction.clamp(0.0, 1.0))),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                    this.dispatch_seek(fraction_from_x(click_bounds.get(), event.position.x), cx);
                }),
            )
            .on_mouse_move(
                cx.listener(move |this, event: &MouseMoveEvent, _window, cx| {
                    if event.dragging() {
                        this.dispatch_seek(
                            fraction_from_x(drag_bounds.get(), event.position.x),
                            cx,
                        );
                    }
                }),
            )
    }

    /// Same click-and-drag mechanics as `seek_bar`, over `set_volume` instead of `seek`.
    fn volume_control(
        &mut self,
        theme: &Theme,
        volume_percent: u8,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let bounds_cell: Rc<Cell<Bounds<Pixels>>> = Rc::new(Cell::new(Bounds::default()));
        let track_bounds = bounds_cell.clone();
        let click_bounds = bounds_cell.clone();
        let drag_bounds = bounds_cell;

        div()
            .id("volume-control")
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap_small)
            .child(
                div()
                    .id("volume-bar")
                    .relative()
                    .w(px(48.0))
                    .h(px(4.0))
                    .rounded(theme.radius_small)
                    .bg(theme.border)
                    .cursor_pointer()
                    .child(
                        canvas(
                            move |bounds, _window, _cx| track_bounds.set(bounds),
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                    .child(
                        div()
                            .h_full()
                            .rounded(theme.radius_small)
                            .bg(theme.accent)
                            .w(relative((volume_percent as f32 / 100.0).clamp(0.0, 1.0))),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                            this.dispatch_player_action(
                                PlayerBarAction::SetVolume(fraction_from_x(
                                    click_bounds.get(),
                                    event.position.x,
                                )),
                                cx,
                            );
                        }),
                    )
                    .on_mouse_move(cx.listener(
                        move |this, event: &MouseMoveEvent, _window, cx| {
                            if event.dragging() {
                                this.dispatch_player_action(
                                    PlayerBarAction::SetVolume(fraction_from_x(
                                        drag_bounds.get(),
                                        event.position.x,
                                    )),
                                    cx,
                                );
                            }
                        },
                    )),
            )
            .child(
                div()
                    .w(px(48.0))
                    .text_color(theme.text_muted)
                    .child(format!("{volume_percent}%")),
            )
    }

    fn transport_controls(
        &mut self,
        theme: &Theme,
        status: PlaybackStatus,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap_small)
            .child(self.transport_button(
                theme,
                "prev",
                "Prev",
                false,
                PlayerBarAction::Previous,
                cx,
            ))
            .child(self.transport_button(
                theme,
                "play-pause",
                if status == PlaybackStatus::Playing {
                    "Pause"
                } else {
                    "Play"
                },
                false,
                PlayerBarAction::TogglePlayPause,
                cx,
            ))
            .child(self.transport_button(theme, "next", "Next", false, PlayerBarAction::Next, cx))
    }

    /// Shuffle, repeat, lyrics and the queue button. Shuffle and repeat show their state
    /// by colour (accent when on) as well as by label, so neither depends on an icon font.
    fn mode_controls(
        &mut self,
        theme: &Theme,
        shuffle: bool,
        repeat: RepeatMode,
        queue_length: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let on_queue_page = matches!(self.route(), Route::Queue);
        let on_lyrics_page = matches!(self.route(), Route::Lyrics);
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap_small)
            .child(self.transport_button(
                theme,
                "shuffle",
                // Plain Arrows-block glyphs only: the fancier shuffle symbols (U+2928
                // and friends) are missing from the fonts on a bare headless box.
                "⇄ Shuffle",
                shuffle,
                PlayerBarAction::ToggleShuffle,
                cx,
            ))
            .child(self.transport_button(
                theme,
                "repeat",
                repeat.label(),
                repeat != RepeatMode::Off,
                PlayerBarAction::CycleRepeat,
                cx,
            ))
            .child(
                div()
                    .id("lyrics-page")
                    .px(theme.gap_small)
                    .py(theme.gap_small)
                    .rounded(theme.radius_small)
                    .cursor_pointer()
                    .bg(if on_lyrics_page {
                        theme.accent
                    } else {
                        theme.surface_active
                    })
                    .text_color(if on_lyrics_page {
                        theme.accent_text
                    } else {
                        theme.text
                    })
                    .when(!on_lyrics_page, |row| {
                        row.hover(|row| row.bg(theme.surface_hover))
                    })
                    .on_click(cx.listener(|this, _event, _window, cx| {
                        this.toggle_lyrics(cx);
                    }))
                    .child("Lyrics"),
            )
            .child(
                div()
                    .id("queue-page")
                    .px(theme.gap_small)
                    .py(theme.gap_small)
                    .rounded(theme.radius_small)
                    .cursor_pointer()
                    .bg(if on_queue_page {
                        theme.accent
                    } else {
                        theme.surface_active
                    })
                    .text_color(if on_queue_page {
                        theme.accent_text
                    } else {
                        theme.text
                    })
                    .when(!on_queue_page, |row| {
                        row.hover(|row| row.bg(theme.surface_hover))
                    })
                    .on_click(cx.listener(|this, _event, _window, cx| {
                        this.navigate(NavAction::GoQueue, cx);
                    }))
                    .child(format!("Queue ({queue_length})")),
            )
    }

    fn transport_button(
        &mut self,
        theme: &Theme,
        id: &'static str,
        label: &'static str,
        active: bool,
        action: PlayerBarAction,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id(SharedString::from(id))
            .px(theme.gap_small)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .bg(if active {
                theme.accent
            } else {
                theme.surface_active
            })
            .text_color(if active {
                theme.accent_text
            } else {
                theme.text
            })
            .hover(|row| row.bg(theme.surface_hover))
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.dispatch_player_action(action, cx);
            }))
            .child(label)
    }
}

fn buffering_indicator(theme: &Theme) -> impl IntoElement + use<> {
    div()
        .px(theme.gap_small)
        .rounded(theme.radius_small)
        .bg(theme.surface_active)
        .text_color(theme.text_muted)
        .child("Buffering…")
}
