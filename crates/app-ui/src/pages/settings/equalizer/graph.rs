use std::cell::Cell;
use std::rc::Rc;

use app_core::{BandKind, EqPoint, EqualizerSettings};
use gpui::{
    Bounds, Context, Hsla, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, ScrollEvent, Styled, canvas, div, prelude::*,
};

use crate::app::AppShell;
use crate::equalizer_action::{step_frequency_hz, step_gain_db, step_q};
use crate::theme::Theme;

use super::axis;
use super::curve::{eq_gridlines, eq_handle, eq_q_shade, paint_curve};
use super::interaction::{curve_grab_index, drag_to_q, fraction_at, pixel_positions, scrolled_up};

/// How close (in pixels) the pointer has to be to a handle to count as "over" it — for
/// selecting, dragging, right-click-removing and the Q wheel. Generous: a 14px dot is a
/// small target to land a mouse on exactly.
const HIT_RADIUS_PX: f32 = 22.0;

impl AppShell {
    /// The graph: a log-frequency, ±15 dB canvas with one draggable handle per point.
    ///
    /// Drag a handle — or the curve itself, within `CURVE_HIT_DISTANCE_PX` of it — to
    /// move a point's frequency and gain; hold Shift while dragging (or scroll the
    /// wheel over it) to change its Q instead; double-click empty space to add a point
    /// there, or a handle to reset its gain to 0; right-click a point or press
    /// Delete/Backspace while it is selected to remove it; the arrow keys nudge the
    /// selected point (Shift = a bigger step). Hit-testing and the axis maths live in
    /// `axis.rs`, pure and unit-tested; this module is only the gpui wiring around them.
    pub(super) fn eq_graph(
        &mut self,
        theme: &Theme,
        equalizer: &EqualizerSettings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let points_eq = equalizer.points();
        let points = points_eq.points.clone();
        let preamp_db = equalizer.preamp_db;
        let selected = self.eq_editor.selected.min(points.len().saturating_sub(1));
        let dragging = self.eq_editor.drag.is_some();
        let grabbable = self.eq_editor.hover_grabbable;

        let bounds_cell: Rc<Cell<Bounds<Pixels>>> = Rc::new(Cell::new(Bounds::default()));
        let paint_bounds = bounds_cell.clone();
        let down_bounds = bounds_cell.clone();
        let move_bounds = bounds_cell.clone();
        let scroll_bounds = bounds_cell.clone();
        let right_click_bounds = bounds_cell.clone();

        let fill_color: Hsla = theme.accent.into();
        let fill_color = fill_color.alpha(0.14);
        let stroke_color: Hsla = theme.accent.into();
        let curve_points = points_eq.clone();

        div()
            .id("eq-graph")
            .track_focus(&self.eq_graph_focus)
            .relative()
            .w_full()
            .h(theme.eq_graph_height)
            .rounded(theme.radius_small)
            .bg(theme.background)
            .border_1()
            .border_color(theme.border)
            .overflow_hidden()
            .cursor_crosshair()
            .when(grabbable && !dragging, |graph| graph.cursor_grab())
            .when(dragging, |graph| graph.cursor_grabbing())
            .child(eq_gridlines(theme))
            .child(
                canvas(
                    move |bounds, _window, _cx| paint_bounds.set(bounds),
                    move |bounds, _state, window, _cx| {
                        paint_curve(
                            bounds,
                            &curve_points,
                            preamp_db,
                            fill_color,
                            stroke_color,
                            window,
                        );
                    },
                )
                .absolute()
                .size_full(),
            )
            .when_some(points.get(selected).copied(), |graph, point| {
                graph.child(eq_q_shade(theme, point))
            })
            .children(points.iter().enumerate().map(|(index, point)| {
                let handle_db =
                    app_core::point_handle_db(point, app_core::GRAPH_SAMPLE_RATE) as f32;
                eq_handle(
                    theme,
                    index,
                    point,
                    handle_db,
                    index == selected,
                    self.eq_editor.drag == Some(index),
                )
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    let bounds = down_bounds.get();
                    let settings = this.eq_settings();
                    let points = settings.points();
                    let positions = pixel_positions(bounds, &points.points);
                    let at = (f32::from(event.position.x), f32::from(event.position.y));
                    match axis::nearest(&positions, at, HIT_RADIUS_PX) {
                        Some(index) if event.click_count >= 2 => {
                            this.eq_graph_focus.focus(window, cx);
                            this.select_eq_point(index, cx);
                            if let Some(point) = points.points.get(index).copied()
                                && point.kind.uses_gain()
                            {
                                this.update_eq_point(
                                    index,
                                    EqPoint {
                                        gain_db: 0.0,
                                        ..point
                                    },
                                    cx,
                                );
                            }
                        }
                        Some(index) => {
                            this.eq_graph_focus.focus(window, cx);
                            this.select_eq_point(index, cx);
                            this.eq_editor.drag = Some(index);
                        }
                        None if event.click_count >= 2 => {
                            this.eq_graph_focus.focus(window, cx);
                            let (fx, fy) = fraction_at(bounds, event.position);
                            let point = EqPoint::new(
                                BandKind::Peak,
                                axis::fraction_to_hz(fx),
                                axis::fraction_to_db(fy),
                                1.41,
                                true,
                            );
                            this.add_eq_point(point, cx);
                        }
                        None => {
                            let (fx, fy) = fraction_at(bounds, event.position);
                            if let Some(index) =
                                curve_grab_index(bounds, &points, settings.preamp_db, fx, fy)
                            {
                                this.eq_graph_focus.focus(window, cx);
                                this.select_eq_point(index, cx);
                                this.eq_editor.drag = Some(index);
                            }
                        }
                    }
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _event: &MouseUpEvent, _window, cx| {
                    if this.eq_editor.drag.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                    let bounds = right_click_bounds.get();
                    let positions = pixel_positions(bounds, &this.eq_settings().points().points);
                    let at = (f32::from(event.position.x), f32::from(event.position.y));
                    if let Some(index) = axis::nearest(&positions, at, HIT_RADIUS_PX) {
                        this.remove_eq_point(index, cx);
                    }
                }),
            )
            .on_mouse_move(
                cx.listener(move |this, event: &MouseMoveEvent, _window, cx| {
                    let bounds = move_bounds.get();
                    let settings = this.eq_settings();
                    let points = settings.points();
                    let at = (f32::from(event.position.x), f32::from(event.position.y));
                    let positions = pixel_positions(bounds, &points.points);
                    let (fx, fy) = fraction_at(bounds, event.position);
                    let grabbable = axis::nearest(&positions, at, HIT_RADIUS_PX).is_some()
                        || curve_grab_index(bounds, &points, settings.preamp_db, fx, fy).is_some();
                    if this.eq_editor.hover_grabbable != grabbable {
                        this.eq_editor.hover_grabbable = grabbable;
                        cx.notify();
                    }

                    if !event.dragging() {
                        return;
                    }
                    let Some(index) = this.eq_editor.drag else {
                        return;
                    };
                    let Some(current) = points.points.get(index).copied() else {
                        return;
                    };
                    let next = if event.modifiers.shift {
                        drag_to_q(bounds, current, event.position)
                    } else {
                        EqPoint {
                            frequency_hz: axis::fraction_to_hz(fx),
                            gain_db: if current.kind.uses_gain() {
                                axis::fraction_to_db(fy)
                            } else {
                                current.gain_db
                            },
                            ..current
                        }
                    };
                    this.update_eq_point(index, next, cx);
                }),
            )
            .on_scroll(cx.listener(move |this, event: &ScrollEvent, _window, cx| {
                let bounds = scroll_bounds.get();
                let points = this.eq_settings().points().points;
                let positions = pixel_positions(bounds, &points);
                let at = (f32::from(event.position.x), f32::from(event.position.y));
                let Some(index) = axis::nearest(&positions, at, HIT_RADIUS_PX) else {
                    return;
                };
                let Some(point) = points.get(index).copied() else {
                    return;
                };
                let delta = scrolled_up(event);
                if delta == 0.0 {
                    return;
                }
                let next = EqPoint {
                    q: step_q(point.q, delta > 0.0, event.modifiers.shift),
                    ..point
                };
                this.update_eq_point(index, next, cx);
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                let shift = event.keystroke.modifiers.shift;
                let index = this.eq_editor.selected;
                let Some(point) = this.eq_settings().points().points.get(index).copied() else {
                    return;
                };
                let next = match event.keystroke.key.as_str() {
                    "left" => Some(EqPoint {
                        frequency_hz: step_frequency_hz(point.frequency_hz, false, shift),
                        ..point
                    }),
                    "right" => Some(EqPoint {
                        frequency_hz: step_frequency_hz(point.frequency_hz, true, shift),
                        ..point
                    }),
                    "up" => Some(EqPoint {
                        gain_db: step_gain_db(point.gain_db, true, shift),
                        ..point
                    }),
                    "down" => Some(EqPoint {
                        gain_db: step_gain_db(point.gain_db, false, shift),
                        ..point
                    }),
                    "backspace" | "delete" => {
                        this.remove_eq_point(index, cx);
                        None
                    }
                    _ => None,
                };
                if let Some(next) = next {
                    this.update_eq_point(index, next, cx);
                }
            }))
    }
}
