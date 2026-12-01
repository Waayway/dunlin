use std::cell::Cell;
use std::rc::Rc;

use app_core::{BandKind, EqPoint, EqualizerSettings};
use gpui::{
    Bounds, Context, Hsla, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PathBuilder, Pixels, Point, ScrollEvent, Styled, canvas, div, point, prelude::*,
    px, relative,
};

use crate::app::AppShell;
use crate::equalizer_action::{step_frequency_hz, step_gain_db, step_q};
use crate::theme::Theme;

use super::axis;

/// How close (in pixels) the pointer has to be to a handle to count as "over" it — for
/// selecting, dragging, right-click-removing and the Q wheel. Generous: a 14px dot is a
/// small target to land a mouse on exactly.
const HIT_RADIUS_PX: f32 = 22.0;

/// The frequency axis's three labelled gridlines.
const FREQUENCY_GRIDLINES: [(f32, &str); 3] = [(100.0, "100"), (1_000.0, "1k"), (10_000.0, "10k")];

/// The dB axis's gridlines, every 5 dB across the whole ±15 range.
const DB_GRIDLINES: [f32; 7] = [-15.0, -10.0, -5.0, 0.0, 5.0, 10.0, 15.0];

impl AppShell {
    /// The graph: a log-frequency, ±15 dB canvas with one draggable handle per point.
    ///
    /// Drag a handle to move its frequency and gain; hold Shift while dragging (or
    /// scroll the wheel over it) to change its Q instead; double-click empty space to
    /// add a point there; right-click a point or press Delete/Backspace while it is
    /// selected to remove it; the arrow keys nudge the selected point (Shift = a bigger
    /// step). Hit-testing and the axis maths live in `axis.rs`, pure and unit-tested;
    /// this module is only the gpui wiring around them.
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
            .children(
                points
                    .iter()
                    .enumerate()
                    .map(|(index, point)| eq_handle(theme, index, point, index == selected)),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    let bounds = down_bounds.get();
                    let positions = pixel_positions(bounds, &this.eq_settings().points().points);
                    let at = (f32::from(event.position.x), f32::from(event.position.y));
                    match axis::nearest(&positions, at, HIT_RADIUS_PX) {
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
                        None => {}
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
                    if !event.dragging() {
                        return;
                    }
                    let Some(index) = this.eq_editor.drag else {
                        return;
                    };
                    let settings = this.eq_settings();
                    let Some(current) = settings.points().points.get(index).copied() else {
                        return;
                    };
                    let bounds = move_bounds.get();
                    let next = if event.modifiers.shift {
                        drag_to_q(bounds, current, event.position)
                    } else {
                        let (fx, fy) = fraction_at(bounds, event.position);
                        EqPoint {
                            frequency_hz: axis::fraction_to_hz(fx),
                            gain_db: axis::fraction_to_db(fy),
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

/// Where `position` (window coordinates) falls inside `bounds`, as an (x, y) fraction
/// pair, each clamped to `0.0..=1.0`.
fn fraction_at(bounds: Bounds<Pixels>, position: Point<Pixels>) -> (f32, f32) {
    let x = if bounds.size.width > px(0.0) {
        ((position.x - bounds.origin.x) / bounds.size.width).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let y = if bounds.size.height > px(0.0) {
        ((position.y - bounds.origin.y) / bounds.size.height).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (x, y)
}

/// Every point's handle position in window pixels, for hit-testing against a mouse
/// event's own `position` (also in window pixels).
fn pixel_positions(bounds: Bounds<Pixels>, points: &[EqPoint]) -> Vec<(f32, f32)> {
    points
        .iter()
        .map(|point| {
            let x = bounds.origin.x + bounds.size.width * axis::hz_to_fraction(point.frequency_hz);
            let y = bounds.origin.y + bounds.size.height * axis::db_to_fraction(point.gain_db);
            (f32::from(x), f32::from(y))
        })
        .collect()
}

/// A Shift-held drag's vertical distance from the point's own (fixed) position maps to
/// a Q change: dragging up narrows the band, dragging down widens it. 150 px is one
/// "octave" of Q (doubles or halves it) — chosen to make a full graph-height drag worth
/// several octaves of Q, not a barely-perceptible nudge or an instant slam to one end.
const Q_DRAG_PIXELS_PER_OCTAVE: f32 = 150.0;

fn drag_to_q(bounds: Bounds<Pixels>, current: EqPoint, position: Point<Pixels>) -> EqPoint {
    let handle_y = bounds.origin.y + bounds.size.height * axis::db_to_fraction(current.gain_db);
    let delta_px = f32::from(handle_y) - f32::from(position.y);
    let q = current.q * 2f32.powf(delta_px / Q_DRAG_PIXELS_PER_OCTAVE);
    EqPoint {
        q: q.clamp(EqPoint::MIN_Q, EqPoint::MAX_Q),
        ..current
    }
}

/// The vertical part of a wheel event, in whatever unit it arrived in — only its sign
/// matters, the same reasoning `volume.rs`'s own `scrolled_up` documents.
fn scrolled_up(event: &ScrollEvent) -> f32 {
    match event.delta {
        gpui::ScrollDelta::Pixels(point) => f32::from(point.y),
        gpui::ScrollDelta::Lines(point) => point.y,
    }
}

fn eq_gridlines(theme: &Theme) -> impl IntoElement + use<> {
    let verticals = FREQUENCY_GRIDLINES.iter().map(|&(hz, label)| {
        let fraction = axis::hz_to_fraction(hz);
        div()
            .absolute()
            .left(relative(fraction))
            .top_0()
            .bottom_0()
            .w(px(1.0))
            .bg(theme.border)
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left(px(2.0))
                    .whitespace_nowrap()
                    .text_color(theme.text_muted)
                    .child(label),
            )
    });
    let horizontals = DB_GRIDLINES.iter().map(|&db| {
        let fraction = axis::db_to_fraction(db);
        let emphasize = db == 0.0;
        div()
            .absolute()
            .top(relative(fraction))
            .left_0()
            .right_0()
            .h(px(1.0))
            .bg(if emphasize {
                theme.text_muted
            } else {
                theme.border
            })
            .child(
                div()
                    .absolute()
                    .right(px(2.0))
                    .top(px(-7.0))
                    .whitespace_nowrap()
                    .text_color(theme.text_muted)
                    .child(format!("{db:+.0}")),
            )
    });
    div()
        .absolute()
        .size_full()
        .children(verticals)
        .children(horizontals)
}

/// The faint shaded region around `point` showing its -3 dB bandwidth — only drawn for
/// the selected point, so the graph is not a haze of overlapping bands at a glance.
fn eq_q_shade(theme: &Theme, point: EqPoint) -> impl IntoElement + use<> {
    let half_octaves = axis::q_bandwidth_octaves(point.q) / 2.0;
    let low = axis::hz_to_fraction(point.frequency_hz / 2f32.powf(half_octaves));
    let high = axis::hz_to_fraction(point.frequency_hz * 2f32.powf(half_octaves));
    let color: Hsla = theme.accent.into();
    div()
        .absolute()
        .left(relative(low))
        .top_0()
        .bottom_0()
        .w(relative((high - low).max(0.0)))
        .bg(color.alpha(0.08))
}

fn eq_handle(
    theme: &Theme,
    index: usize,
    point: &EqPoint,
    selected: bool,
) -> impl IntoElement + use<> {
    let size = if selected {
        theme.eq_handle_size_selected
    } else {
        theme.eq_handle_size
    };
    let color = theme.eq_point_colors[index % theme.eq_point_colors.len()];
    div()
        .id(("eq-handle", index))
        .absolute()
        .left(relative(axis::hz_to_fraction(point.frequency_hz)))
        .top(relative(axis::db_to_fraction(point.gain_db)))
        .ml(-(size / 2.0))
        .mt(-(size / 2.0))
        .size(size)
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(color)
        .opacity(if point.enabled { 1.0 } else { 0.45 })
        .border_2()
        .border_color(if selected { theme.text } else { color })
        .cursor_pointer()
        .text_color(theme.background)
        .child(format!("{}", index + 1))
}

fn paint_curve(
    bounds: Bounds<Pixels>,
    points: &app_core::ParametricEq,
    preamp_db: f32,
    fill_color: Hsla,
    stroke_color: Hsla,
    window: &mut gpui::Window,
) {
    let samples: Vec<(f32, f32)> = app_core::log_spaced_hz(
        EqPoint::MIN_FREQUENCY_HZ,
        EqPoint::MAX_FREQUENCY_HZ,
        app_core::GRAPH_POINTS,
    )
    .into_iter()
    .map(|hz| {
        let db = app_core::response_db(points, preamp_db, hz, app_core::GRAPH_SAMPLE_RATE) as f32;
        (axis::hz_to_fraction(hz), axis::db_to_fraction(db))
    })
    .collect();
    let Some(&(first_x, first_y)) = samples.first() else {
        return;
    };
    let Some(&(last_x, _)) = samples.last() else {
        return;
    };
    let to_px = |x: f32, y: f32| {
        point(
            bounds.origin.x + bounds.size.width * x,
            bounds.origin.y + bounds.size.height * y,
        )
    };
    let baseline = axis::db_to_fraction(0.0);

    let mut fill = PathBuilder::fill();
    fill.move_to(to_px(first_x, baseline));
    fill.line_to(to_px(first_x, first_y));
    for &(x, y) in &samples[1..] {
        fill.line_to(to_px(x, y));
    }
    fill.line_to(to_px(last_x, baseline));
    fill.close();
    if let Ok(path) = fill.build() {
        window.paint_path(path, fill_color);
    }

    let mut stroke = PathBuilder::stroke(px(1.5));
    stroke.move_to(to_px(first_x, first_y));
    for &(x, y) in &samples[1..] {
        stroke.line_to(to_px(x, y));
    }
    if let Ok(path) = stroke.build() {
        window.paint_path(path, stroke_color);
    }
}
