use gpui::{
    Context, IntoElement, MouseButton, MouseDownEvent, Styled, canvas, div, prelude::*, relative,
};

use crate::app::AppShell;
use crate::components::slider::fraction_from_x;
use crate::player_bar_state::PlayerBarViewModel;
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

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
                    .numeric()
                    .text_color(theme.text_muted)
                    .child(vm.position_label.clone()),
            )
            .child(self.seek_bar(theme, vm.progress_fraction, cx))
            .child(
                div()
                    .w(theme.row_duration_width)
                    .text_right()
                    .numeric()
                    .text_color(theme.text_muted)
                    .child(vm.duration_label.clone()),
            )
    }

    /// D-13: the painted rail stays thin, but the click/drag target around it is the
    /// full `rail_hit_height` (20px) — and, once a drag starts, `app.rs`'s own
    /// window-wide mouse-move/up pair (not this element's) is what actually keeps
    /// tracking it, since the pointer routinely ends up off this thin a rail mid-drag.
    /// While dragging, the knob and fill follow `self.seek_drag`'s own live preview
    /// instead of the player's real (unmoving) position; only the eventual mouse-up
    /// commits a real seek, rather than one firing on every pixel of movement.
    fn seek_bar(
        &mut self,
        theme: &Theme,
        fraction: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let bounds_cell = self.seek_bar_bounds.clone();
        let paint_bounds = bounds_cell.clone();
        let click_bounds = bounds_cell;

        let knob_fraction = self.seek_drag.unwrap_or(fraction).clamp(0.0, 1.0);
        div()
            .id("seek-bar")
            .relative()
            .flex_1()
            .h(theme.rail_hit_height)
            .flex()
            .items_center()
            .cursor_pointer()
            .child(
                div()
                    .id("seek-bar-visual")
                    .group("seek-bar")
                    .relative()
                    .w_full()
                    .h(theme.rail_height_hover)
                    .justify_center()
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
                                    move |bounds, _window, _cx| paint_bounds.set(bounds),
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
                        // The hover-only knob: a small circle at the fill's leading
                        // edge, invisible until `seek-bar` as a whole is hovered
                        // (`group`/`group_hover` rather than this element's own
                        // `.hover()`, since the pointer is usually over the rail
                        // beneath it, not this 8px dot).
                        div()
                            .absolute()
                            .left(relative(knob_fraction))
                            .ml(-theme.gap_small)
                            .size(theme.gap)
                            .rounded_full()
                            .bg(theme.accent)
                            .opacity(0.0)
                            .group_hover("seek-bar", |style| style.opacity(1.0)),
                    ),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                    this.move_seek_drag(fraction_from_x(click_bounds.get(), event.position.x), cx);
                }),
            )
    }
}
