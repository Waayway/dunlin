//! The mouse/keyboard wiring shared by the point panel's frequency, gain and Q
//! sliders: all three are "drag or click [`slider_rail`] to a fraction, or use the
//! focused arrow keys/wheel to step" over a `f32` value, differing only in how a
//! fraction maps to that value and how a step moves it — both pure functions supplied
//! by the caller (`axis::fraction_to_hz`/`equalizer_action::step_frequency_hz` and so
//! on), so this module stays ignorant of what the value actually means.

use std::cell::Cell;
use std::rc::Rc;

use app_core::EqPoint;
use gpui::{
    Bounds, Context, Div, FocusHandle, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    Pixels, ScrollEvent, Stateful, prelude::*,
};

use crate::app::AppShell;
use crate::components::slider::{fraction_from_x, slider_rail};
use crate::theme::Theme;

/// The vertical part of a wheel event, in whatever unit it arrived in — only its sign
/// matters, the same reasoning `volume.rs`'s own `scrolled_up` documents.
fn scrolled_up(event: &ScrollEvent) -> f32 {
    match event.delta {
        gpui::ScrollDelta::Pixels(point) => f32::from(point.y),
        gpui::ScrollDelta::Lines(point) => point.y,
    }
}

/// One rail, wired to edit point `index`'s own value: `current` is this field's value
/// right now (what `step` moves from), `to_fraction`/`from_fraction` are the axis
/// mapping (log for frequency/Q, linear-with-a-detent for gain), `apply` puts a new
/// value back into an `EqPoint`, and `step` is the keyboard/wheel step (already
/// clamped to the field's own range). Disabled when the field does not apply to this
/// point's kind (gain on a low/high-pass): rendered inert, no listeners attached, so
/// it cannot be dragged, clicked or focused into changing a value nobody can see.
#[allow(clippy::too_many_arguments)]
pub(super) fn eq_slider_field(
    theme: &Theme,
    cx: &mut Context<AppShell>,
    id: impl Into<gpui::ElementId>,
    focus: &FocusHandle,
    index: usize,
    point: EqPoint,
    current: f32,
    disabled: bool,
    to_fraction: impl Fn(f32) -> f32,
    from_fraction: impl Fn(f32) -> f32 + Copy + 'static,
    apply: impl Fn(EqPoint, f32) -> EqPoint + Copy + 'static,
    step: impl Fn(f32, bool, bool) -> f32 + Copy + 'static,
) -> Stateful<Div> {
    let bounds_cell: Rc<Cell<Bounds<Pixels>>> = Rc::new(Cell::new(Bounds::default()));
    let click_bounds = bounds_cell.clone();
    let drag_bounds = bounds_cell.clone();
    let key_focus = focus.clone();

    let slider = slider_rail(
        theme,
        id,
        to_fraction(current),
        theme.eq_field_slider_width,
        focus,
        disabled,
        bounds_cell,
    );
    if disabled {
        return slider;
    }
    slider
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |shell, event: &MouseDownEvent, window, cx| {
                key_focus.focus(window, cx);
                let value = from_fraction(fraction_from_x(click_bounds.get(), event.position.x));
                shell.update_eq_point(index, apply(point, value), cx);
            }),
        )
        .on_mouse_move(
            cx.listener(move |shell, event: &MouseMoveEvent, _window, cx| {
                if !event.dragging() {
                    return;
                }
                let value = from_fraction(fraction_from_x(drag_bounds.get(), event.position.x));
                shell.update_eq_point(index, apply(point, value), cx);
            }),
        )
        .on_key_down(
            cx.listener(move |shell, event: &KeyDownEvent, _window, cx| {
                let shift = event.keystroke.modifiers.shift;
                let value = match event.keystroke.key.as_str() {
                    "left" => step(current, false, shift),
                    "right" => step(current, true, shift),
                    _ => return,
                };
                shell.update_eq_point(index, apply(point, value), cx);
            }),
        )
        .on_scroll(cx.listener(move |shell, event: &ScrollEvent, _window, cx| {
            let delta = scrolled_up(event);
            if delta == 0.0 {
                return;
            }
            let value = step(current, delta > 0.0, event.modifiers.shift);
            shell.update_eq_point(index, apply(point, value), cx);
        }))
}
