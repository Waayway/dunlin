//! The graph's pixel-space hit-testing: turning a mouse event's window position into
//! a fraction, finding which point (if any) it hits — a handle directly, or the curve
//! itself close enough to grab — and what a Shift-held drag does to Q. Split out of
//! `graph.rs` so that file stays about wiring gpui's mouse/keyboard events, not about
//! the geometry those events are tested against.

use app_core::EqPoint;
use gpui::{Bounds, Pixels, Point, ScrollEvent, px};

use super::axis;

/// How close (in pixels, vertically) the pointer has to be to the drawn curve itself to
/// grab the nearest point under it — curve-grab, the brief's "can I just drag the eq
/// around?": press anywhere the filled curve is visibly drawn, not only exactly on a
/// point's own handle.
pub(super) const CURVE_HIT_DISTANCE_PX: f32 = 16.0;

/// A Shift-held drag's vertical distance from the point's own (fixed) position maps to
/// a Q change: dragging up narrows the band, dragging down widens it. 150 px is one
/// "octave" of Q (doubles or halves it) — chosen to make a full graph-height drag worth
/// several octaves of Q, not a barely-perceptible nudge or an instant slam to one end.
const Q_DRAG_PIXELS_PER_OCTAVE: f32 = 150.0;

/// Where `position` (window coordinates) falls inside `bounds`, as an (x, y) fraction
/// pair, each clamped to `0.0..=1.0`.
pub(super) fn fraction_at(bounds: Bounds<Pixels>, position: Point<Pixels>) -> (f32, f32) {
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
/// event's own `position` (also in window pixels). Uses
/// [`app_core::point_handle_db`], not the raw `gain_db` field, so a low/high-pass's
/// hit box sits where its handle is actually drawn.
pub(super) fn pixel_positions(bounds: Bounds<Pixels>, points: &[EqPoint]) -> Vec<(f32, f32)> {
    points
        .iter()
        .map(|point| {
            let handle_db = app_core::point_handle_db(point, app_core::GRAPH_SAMPLE_RATE) as f32;
            let x = bounds.origin.x + bounds.size.width * axis::hz_to_fraction(point.frequency_hz);
            let y = bounds.origin.y + bounds.size.height * axis::db_to_fraction(handle_db);
            (f32::from(x), f32::from(y))
        })
        .collect()
}

/// Whether (`fx`, `fy`) (fractions) is close enough to the drawn curve to grab it, and
/// if so, which point — the nearest one by frequency, since the curve itself has no
/// "owner" at a given x beyond that.
pub(super) fn curve_grab_index(
    bounds: Bounds<Pixels>,
    points: &app_core::ParametricEq,
    preamp_db: f32,
    fx: f32,
    fy: f32,
) -> Option<usize> {
    if points.points.is_empty() || bounds.size.height <= px(0.0) {
        return None;
    }
    let curve_y = axis::curve_y_fraction(points, preamp_db, fx);
    let tolerance = CURVE_HIT_DISTANCE_PX / f32::from(bounds.size.height);
    if !axis::near_curve(fy, curve_y, tolerance) {
        return None;
    }
    let x_fractions: Vec<f32> = points
        .points
        .iter()
        .map(|point| axis::hz_to_fraction(point.frequency_hz))
        .collect();
    axis::nearest_by_x(&x_fractions, fx)
}

pub(super) fn drag_to_q(
    bounds: Bounds<Pixels>,
    current: EqPoint,
    position: Point<Pixels>,
) -> EqPoint {
    let handle_db = app_core::point_handle_db(&current, app_core::GRAPH_SAMPLE_RATE) as f32;
    let handle_y = bounds.origin.y + bounds.size.height * axis::db_to_fraction(handle_db);
    let delta_px = f32::from(handle_y) - f32::from(position.y);
    let q = current.q * 2f32.powf(delta_px / Q_DRAG_PIXELS_PER_OCTAVE);
    EqPoint {
        q: q.clamp(EqPoint::MIN_Q, EqPoint::MAX_Q),
        ..current
    }
}

/// The vertical part of a wheel event, in whatever unit it arrived in — only its sign
/// matters, the same reasoning `volume.rs`'s own `scrolled_up` documents.
pub(super) fn scrolled_up(event: &ScrollEvent) -> f32 {
    match event.delta {
        gpui::ScrollDelta::Pixels(point) => f32::from(point.y),
        gpui::ScrollDelta::Lines(point) => point.y,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::BandKind;
    use gpui::{Bounds, point, size};

    fn bounds(width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(0.0), px(0.0)), size(px(width), px(height)))
    }

    #[test]
    fn fraction_at_clamps_to_the_elements_own_bounds() {
        let b = bounds(200.0, 100.0);
        assert_eq!(fraction_at(b, point(px(-50.0), px(-50.0))), (0.0, 0.0));
        assert_eq!(fraction_at(b, point(px(250.0), px(150.0))), (1.0, 1.0));
        assert_eq!(fraction_at(b, point(px(100.0), px(50.0))), (0.5, 0.5));
    }

    #[test]
    fn curve_grab_finds_the_nearest_point_when_the_pointer_is_near_the_curve() {
        let eq = app_core::ParametricEq::new([
            EqPoint::new(BandKind::Peak, 100.0, 0.0, 1.41, true),
            EqPoint::new(BandKind::Peak, 10_000.0, 0.0, 1.41, true),
        ]);
        let b = bounds(200.0, 100.0);
        // A flat curve sits at the 0 dB fraction (0.5) everywhere; near that y, close
        // to the low point's own x, should grab point 0.
        let fx = axis::hz_to_fraction(100.0);
        let index = curve_grab_index(b, &eq, 0.0, fx, 0.5);
        assert_eq!(index, Some(0));
    }

    #[test]
    fn curve_grab_is_none_when_the_pointer_is_far_from_the_curve() {
        let eq =
            app_core::ParametricEq::new([EqPoint::new(BandKind::Peak, 1_000.0, 0.0, 1.41, true)]);
        let b = bounds(200.0, 100.0);
        let fx = axis::hz_to_fraction(1_000.0);
        assert_eq!(curve_grab_index(b, &eq, 0.0, fx, 0.95), None);
    }

    #[test]
    fn drag_to_q_narrows_when_dragging_up_and_widens_when_dragging_down() {
        let b = bounds(200.0, 300.0);
        let point = EqPoint::new(BandKind::Peak, 1_000.0, 0.0, 1.0, true);
        let handle_y = b.origin.y + b.size.height * axis::db_to_fraction(0.0);
        let up = drag_to_q(b, point, gpui::point(px(0.0), handle_y - px(150.0)));
        let down = drag_to_q(b, point, gpui::point(px(0.0), handle_y + px(150.0)));
        assert!(
            up.q > point.q,
            "dragging up should narrow (raise) Q: {}",
            up.q
        );
        assert!(
            down.q < point.q,
            "dragging down should widen (lower) Q: {}",
            down.q
        );
    }
}
