//! The graph's drawing: the gridlines, the filled/stroked response curve and each
//! point's numbered handle. Split out of `graph.rs` so that file stays about the
//! mouse/keyboard wiring, not about what gets painted.

use app_core::EqPoint;
use gpui::{
    Bounds, Hsla, IntoElement, PathBuilder, Pixels, Styled, div, point, prelude::*, px, relative,
};

use crate::theme::Theme;
use crate::theme::type_scale::{CAPTION, TypeScaleExt};

use super::axis;

/// The frequency axis's three labelled gridlines.
pub(super) const FREQUENCY_GRIDLINES: [(f32, &str); 3] =
    [(100.0, "100"), (1_000.0, "1k"), (10_000.0, "10k")];

/// The dB axis's gridlines, every 5 dB across the whole ±15 range.
pub(super) const DB_GRIDLINES: [f32; 7] = [-15.0, -10.0, -5.0, 0.0, 5.0, 10.0, 15.0];

/// A point number at or above this needs the smaller handle font to fit (11, 12).
const TWO_DIGIT_POINT_NUMBER: usize = 10;

pub(super) fn eq_gridlines(theme: &Theme) -> impl IntoElement + use<> {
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
    });
    // D-39: a label centred *exactly* on its own line, drawn in pixels rather than
    // nested inside that line's `relative(fraction)` div (the old layout, which only
    // ever offset the label by a fixed `-7px` — too little to clear the line's own
    // stroke at every step, and nowhere near enough at the ±15 dB edges, where the
    // label needs to move entirely inside the graph rather than follow its line off
    // the edge). `half_label` insets the usable range so the topmost/bottommost labels
    // still have room to sit beside their line instead of overflowing the graph.
    let half_label = CAPTION.line_height / 2.0;
    let floor = half_label;
    let ceiling = theme.eq_graph_height - half_label;
    let labels = DB_GRIDLINES.iter().map(|&db| {
        let raw_center = theme.eq_graph_height * axis::db_to_fraction(db);
        let center = if raw_center < floor {
            floor
        } else if raw_center > ceiling {
            ceiling
        } else {
            raw_center
        };
        div()
            .absolute()
            .top(center - half_label)
            .left(px(2.0))
            .whitespace_nowrap()
            .type_caption()
            .text_color(theme.text_muted)
            .child(format!("{db:+.0}"))
    });
    // Left edge, not the right: a point near the top of the frequency range (16 kHz
    // and up) sits close enough to the right edge that a label drawn there would
    // overlap its handle — see the brief's own screenshot note.
    div()
        .absolute()
        .size_full()
        .children(verticals)
        .children(horizontals)
        .children(labels)
}

/// The faint shaded region around `point` showing its -3 dB bandwidth — only drawn for
/// the selected point, so the graph is not a haze of overlapping bands at a glance.
pub(super) fn eq_q_shade(theme: &Theme, point: EqPoint) -> impl IntoElement + use<> {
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

/// One point's handle: a numbered, coloured dot at its (frequency, handle-gain)
/// position — `handle_db` is [`app_core::point_handle_db`], not the raw `gain_db`
/// field, so a low-pass/high-pass handle sits on the curve it actually draws rather
/// than at a stored gain nobody can edit. `grabbing` picks the "closed hand" cursor
/// while this exact handle is the one being dragged; otherwise it offers the "open
/// hand" to show it can be.
pub(super) fn eq_handle(
    theme: &Theme,
    index: usize,
    point: &EqPoint,
    handle_db: f32,
    selected: bool,
    grabbing: bool,
) -> impl IntoElement + use<> {
    let size = if selected {
        theme.eq_handle_size_selected
    } else {
        theme.eq_handle_size
    };
    let color = theme.eq_point_colors[index % theme.eq_point_colors.len()];
    let font_size = if index + 1 >= TWO_DIGIT_POINT_NUMBER {
        theme.eq_handle_font_size_small
    } else {
        theme.eq_handle_font_size
    };
    div()
        .id(("eq-handle", index))
        .absolute()
        .left(relative(axis::hz_to_fraction(point.frequency_hz)))
        .top(relative(axis::db_to_fraction(handle_db)))
        .ml(-(size / 2.0))
        .mt(-(size / 2.0))
        .size(size)
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .rounded_full()
        .bg(color)
        .opacity(if point.enabled { 1.0 } else { 0.45 })
        .border_2()
        .border_color(if selected { theme.text } else { color })
        .when(grabbing, |handle| handle.cursor_grabbing())
        .when(!grabbing, |handle| handle.cursor_grab())
        .text_size(font_size)
        .text_color(theme.background)
        .child(format!("{}", index + 1))
}

pub(super) fn paint_curve(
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
