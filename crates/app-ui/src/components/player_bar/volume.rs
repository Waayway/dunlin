use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Bounds, Context, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Styled,
    canvas, div, prelude::*, relative,
};

use crate::app::AppShell;
use crate::components::icon::icon;
use crate::components::player_bar::seek_row::fraction_from_x;
use crate::player_bar_state::{PlayerBarAction, PlayerBarViewModel};
use crate::theme::Theme;

impl AppShell {
    /// The volume icon (reflecting the current level/mute state) and its click-and-drag
    /// slider — the same mouse-down/mouse-move-while-dragging mechanics as the seek bar,
    /// just over `SetVolume` instead of `Seek`. `narrow` shrinks the slider at the bar's
    /// lowest responsive tier instead of hiding it outright: volume is one control the
    /// brief never says to drop entirely.
    pub(crate) fn player_bar_volume(
        &mut self,
        theme: &Theme,
        vm: &PlayerBarViewModel,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let width = if narrow {
            theme.volume_slider_width_narrow
        } else {
            theme.volume_slider_width
        };
        div()
            .id("volume-control")
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap_small)
            .child(icon(vm.volume_icon(), theme.icon_size, theme.text_muted))
            .child(self.volume_slider(theme, vm.volume_percent, width, cx))
    }

    fn volume_slider(
        &mut self,
        theme: &Theme,
        volume_percent: u8,
        width: Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let bounds_cell: Rc<Cell<Bounds<Pixels>>> = Rc::new(Cell::new(Bounds::default()));
        let track_bounds = bounds_cell.clone();
        let click_bounds = bounds_cell.clone();
        let drag_bounds = bounds_cell;

        div()
            .id("volume-bar")
            .relative()
            .w(width)
            .h(theme.rail_height)
            .rounded(theme.radius_small)
            .bg(theme.border)
            .cursor_pointer()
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
            .on_mouse_move(
                cx.listener(move |this, event: &MouseMoveEvent, _window, cx| {
                    if event.dragging() {
                        this.dispatch_player_action(
                            PlayerBarAction::SetVolume(fraction_from_x(
                                drag_bounds.get(),
                                event.position.x,
                            )),
                            cx,
                        );
                    }
                }),
            )
    }
}
