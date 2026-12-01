use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Bounds, Div, ElementId, FocusHandle, Pixels, Stateful, Styled, canvas, div, prelude::*, px,
    relative,
};

use crate::theme::Theme;

/// Where within a bar's own width (0.0 to 1.0) a point at `x` falls, clamped — the
/// shared math behind the seek bar, the volume slider and every parametric-EQ field
/// slider, which only differ in what they do with the resulting fraction.
pub(crate) fn fraction_from_x(bounds: Bounds<Pixels>, x: Pixels) -> f32 {
    if bounds.size.width <= px(0.0) {
        return 0.0;
    }
    ((x - bounds.origin.x) / bounds.size.width).clamp(0.0, 1.0)
}

/// The rail every draggable value control on this shell shares: a thin bar, filled up
/// to `position` (0.0..=1.0), thickening slightly on hover, focusable for the arrow
/// keys. `bounds` is written by this element's own canvas child on every layout — the
/// same `Rc<Cell<Bounds<Pixels>>>` trick the seek bar already used — so the caller can
/// read it back in its own mouse handlers to turn a window-space position into a
/// fraction with [`fraction_from_x`]. What a fraction *means* (a linear volume, a
/// log-mapped frequency, a detented gain) is the caller's business, not this
/// component's: it only renders and hands back the bounds, and the caller chains its
/// own `on_mouse_down`/`on_mouse_move`/`on_key_down`/`on_scroll`.
pub(crate) fn slider_rail(
    theme: &Theme,
    id: impl Into<ElementId>,
    position: f32,
    width: Pixels,
    focus: &FocusHandle,
    disabled: bool,
    bounds: Rc<Cell<Bounds<Pixels>>>,
) -> Stateful<Div> {
    div()
        .id(id)
        .track_focus(focus)
        .relative()
        .w(width)
        .h(theme.rail_height)
        .rounded(theme.radius_small)
        .bg(theme.border)
        .opacity(if disabled { 0.5 } else { 1.0 })
        .when(!disabled, |rail| {
            rail.cursor_pointer()
                .hover(|rail| rail.h(theme.rail_height_hover))
        })
        .child(
            canvas(
                move |layout_bounds, _window, _cx| bounds.set(layout_bounds),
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
}
