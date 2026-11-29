use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Bounds, Context, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    Pixels, ScrollEvent, Styled, canvas, div, prelude::*, relative,
};

use crate::app::AppShell;
use crate::components::icon::icon;
use crate::components::player_bar::seek_row::fraction_from_x;
use crate::components::tooltip::simple_tooltip;
use crate::player_bar_state::PlayerBarViewModel;
use crate::theme::Theme;
use crate::volume_action::wheel_delta;

impl AppShell {
    /// The volume control: the icon (which doubles as the mute button), the
    /// click-and-drag slider, and the dB readout, which is always visible — the slider
    /// is a dB curve (`app_core::volume`), and a logarithmic slider with no number next
    /// to it is a guessing game. `narrow` shrinks the slider at the bar's lowest
    /// responsive tier instead of hiding it outright: volume is one control the brief
    /// never says to drop entirely, and the readout is the brief's own exception — it
    /// stays at every width (it fits at 900px; see the phase report's screenshots).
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
        let muted = vm.is_muted();
        div()
            .id("volume-control")
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap_small)
            .child(
                div()
                    .id("volume-mute")
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _event, _window, cx| this.toggle_mute(cx)))
                    .child(icon(vm.volume_icon(), theme.icon_size, theme.text_muted))
                    .tooltip(simple_tooltip(if muted { "Unmute" } else { "Mute" })),
            )
            .child(self.volume_slider(theme, vm.volume_position, width, cx))
            .child(
                // Fixed width and right-aligned, so "-6 dB" growing into "-45 dB" (or
                // "Mute") never nudges the controls either side of it.
                div()
                    .w(theme.volume_readout_width)
                    .flex_none()
                    .whitespace_nowrap()
                    .text_right()
                    .text_color(theme.text_muted)
                    .child(vm.volume_label.clone()),
            )
    }

    /// The rail. Same mouse-down/mouse-move-while-dragging mechanics as the seek bar
    /// (including the `canvas` child that records this element's own bounds, since gpui
    /// reports mouse positions in window coordinates), over the slider **position**
    /// rather than a seek fraction: `set_volume_position` is what turns it into the
    /// engine's linear gain and remembers it in the settings.
    ///
    /// Focusable, which is what gives it Up/Down (2 % per press, about 1.2 dB) and
    /// Shift+Up/Down (5 %) without taking the plain arrow keys away from the shell's
    /// seek shortcuts; the mouse wheel over it does the same thing without the focus,
    /// because a wheel event already says where the pointer is.
    fn volume_slider(
        &mut self,
        theme: &Theme,
        position: f32,
        width: Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let bounds_cell: Rc<Cell<Bounds<Pixels>>> = Rc::new(Cell::new(Bounds::default()));
        let track_bounds = bounds_cell.clone();
        let click_bounds = bounds_cell.clone();
        let drag_bounds = bounds_cell;
        let focus = self.volume_focus.clone();

        div()
            .id("volume-bar")
            .track_focus(&self.volume_focus)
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
                    .w(relative(position.clamp(0.0, 1.0))),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    // Clicking the rail also focuses it, so the arrows carry on from
                    // wherever the click landed.
                    focus.focus(window, cx);
                    this.set_volume_position(
                        fraction_from_x(click_bounds.get(), event.position.x),
                        cx,
                    );
                }),
            )
            .on_mouse_move(
                cx.listener(move |this, event: &MouseMoveEvent, _window, cx| {
                    if event.dragging() {
                        this.set_volume_position(
                            fraction_from_x(drag_bounds.get(), event.position.x),
                            cx,
                        );
                    }
                }),
            )
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                let shift = event.keystroke.modifiers.shift;
                match event.keystroke.key.as_str() {
                    "up" => this.nudge_volume(wheel_delta(1.0, shift), cx),
                    "down" => this.nudge_volume(wheel_delta(-1.0, shift), cx),
                    _ => {}
                }
            }))
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| {
                let shift = event.modifiers.shift;
                let delta = wheel_delta(scrolled_up(event), shift);
                if delta != 0.0 {
                    this.nudge_volume(delta, cx);
                }
            }))
    }
}

/// The vertical part of a wheel event, in whatever unit it arrived in — only its sign
/// matters to the volume (one notch is one step, however far the platform says it went).
fn scrolled_up(event: &ScrollEvent) -> f32 {
    match event.delta {
        gpui::ScrollDelta::Pixels(point) => f32::from(point.y),
        gpui::ScrollDelta::Lines(point) => point.y,
    }
}
