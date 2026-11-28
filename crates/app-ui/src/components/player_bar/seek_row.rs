use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Bounds, Context, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Styled,
    canvas, div, prelude::*, relative,
};

use crate::app::AppShell;
use crate::player_bar_state::PlayerBarViewModel;
use crate::theme::Theme;

/// Where within a bar's own width (0.0 to 1.0) a point at `x` falls, clamped — the
/// shared math behind both the seek bar and the volume slider, which only differ in
/// what they do with the resulting fraction.
pub(super) fn fraction_from_x(bounds: Bounds<Pixels>, x: Pixels) -> f32 {
    if bounds.size.width <= gpui::px(0.0) {
        return 0.0;
    }
    ((x - bounds.origin.x) / bounds.size.width).clamp(0.0, 1.0)
}

impl AppShell {
    /// Row 1: the full-width seek bar, elapsed on the left and the track's total on
    /// the right — both tabular-figure, fixed-width labels so they never shift as the
    /// digits change. The rail itself is the same click-and-drag element `player_bar.rs`
    /// had before this split (a transparent `canvas` child records this element's own
    /// bounds on every layout, since gpui gives mouse positions in window coordinates,
    /// not element-local ones), just thin by default and thicker on hover.
    pub(crate) fn player_bar_seek_row(
        &mut self,
        theme: &Theme,
        vm: &PlayerBarViewModel,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .h(theme.player_bar_seek_row_height)
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap_small)
            .px(theme.padding)
            .child(
                div()
                    .w(theme.row_duration_width)
                    .text_color(theme.text_muted)
                    .child(vm.position_label.clone()),
            )
            .child(self.seek_bar(theme, vm.progress_fraction, cx))
            .child(
                div()
                    .w(theme.row_duration_width)
                    .text_right()
                    .text_color(theme.text_muted)
                    .child(vm.duration_label.clone()),
            )
    }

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

        let knob_fraction = fraction.clamp(0.0, 1.0);
        div()
            .id("seek-bar")
            .group("seek-bar")
            .relative()
            .flex_1()
            .h(theme.rail_height_hover)
            .justify_center()
            .cursor_pointer()
            .child(
                div()
                    .id("seek-bar-rail")
                    .relative()
                    .w_full()
                    .h(theme.rail_height)
                    .rounded(theme.radius_small)
                    .bg(theme.border)
                    .hover(|rail| rail.h(theme.rail_height_hover))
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
                            .w(relative(knob_fraction)),
                    ),
            )
            .child(
                // The hover-only knob: a small circle at the fill's leading edge,
                // invisible until `seek-bar` as a whole is hovered (`group`/
                // `group_hover` rather than this element's own `.hover()`, since the
                // pointer is usually over the rail beneath it, not this 8px dot).
                div()
                    .absolute()
                    .left(relative(knob_fraction))
                    .ml(-theme.gap_small)
                    .size(theme.gap)
                    .rounded_full()
                    .bg(theme.accent)
                    .opacity(0.0)
                    .group_hover("seek-bar", |style| style.opacity(1.0)),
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
}
