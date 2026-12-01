use serde::{Deserialize, Serialize};

use crate::eq_point::EqPoint;

/// The points a graphic equalizer curve is drawn from: 1 to 12 of them, each with its
/// own kind, frequency, gain, Q and enabled flag.
///
/// Stored as plain `points` rather than a fixed-size layout (the ten-band equalizer's
/// `EqBandGains` before this phase): a point can sit anywhere on the frequency axis, be
/// added or removed, and change kind, so there is no fixed index for a settings file or
/// a draw loop to key off. The count is kept inside 1..=12 by every method here except
/// direct field access, which a hand-edited file can still produce — [`Self::clamped`]
/// is what a loaded settings file is always run through.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParametricEq {
    pub points: Vec<EqPoint>,
}

impl ParametricEq {
    pub const MIN_POINTS: usize = 1;
    pub const MAX_POINTS: usize = 12;

    /// Clamps every point's own ranges and the 1..=12 count.
    pub fn new(points: impl IntoIterator<Item = EqPoint>) -> Self {
        Self {
            points: points.into_iter().collect(),
        }
        .clamped()
    }

    /// Whether every point is flat — the one case the engine is required to pass
    /// through bit for bit.
    pub fn is_flat(&self) -> bool {
        self.points.iter().all(EqPoint::is_flat)
    }

    /// Re-applies every point's own ranges and the 1..=12 count, for a hand-edited file.
    /// An empty list becomes one flat point rather than staying empty: the settings page
    /// always has at least one point to show and drag, which is the floor
    /// [`Self::with_point_removed`] also keeps.
    pub fn clamped(self) -> Self {
        let mut points: Vec<EqPoint> = self.points.into_iter().map(EqPoint::clamped).collect();
        points.truncate(Self::MAX_POINTS);
        if points.is_empty() {
            points.push(EqPoint::default());
        }
        Self { points }
    }

    /// Adds `point`, clamped. Does nothing once [`Self::MAX_POINTS`] are already there —
    /// the graph has nowhere left to put a thirteenth handle.
    pub fn with_point_added(mut self, point: EqPoint) -> Self {
        if self.points.len() < Self::MAX_POINTS {
            self.points.push(point.clamped());
        }
        self
    }

    /// Removes point `index`. Does nothing if `index` is out of range or removing it
    /// would leave none — the floor [`Self::clamped`] also keeps.
    pub fn with_point_removed(mut self, index: usize) -> Self {
        if index < self.points.len() && self.points.len() > Self::MIN_POINTS {
            self.points.remove(index);
        }
        self
    }

    /// Replaces point `index` with `point`, clamped. Does nothing if `index` is out of
    /// range, so a stale selection (the point it named was just removed) cannot panic or
    /// conjure a point out of thin air.
    pub fn with_point_updated(mut self, index: usize, point: EqPoint) -> Self {
        if let Some(slot) = self.points.get_mut(index) {
            *slot = point.clamped();
        }
        self
    }
}

impl Default for ParametricEq {
    fn default() -> Self {
        Self {
            points: vec![EqPoint::default()],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BandKind;

    #[test]
    fn the_default_is_one_flat_point() {
        let flat = ParametricEq::default();
        assert_eq!(flat.points.len(), 1);
        assert!(flat.is_flat());
    }

    #[test]
    fn an_empty_list_is_clamped_up_to_one_flat_point() {
        let clamped = ParametricEq { points: Vec::new() }.clamped();
        assert_eq!(clamped.points.len(), 1);
        assert!(clamped.is_flat());
    }

    #[test]
    fn more_than_twelve_points_is_clamped_down_to_twelve() {
        let many = (0..20)
            .map(|i| EqPoint::new(BandKind::Peak, 100.0 + i as f32, 1.0, 1.41, true))
            .collect::<Vec<_>>();
        let clamped = ParametricEq { points: many }.clamped();
        assert_eq!(clamped.points.len(), ParametricEq::MAX_POINTS);
    }

    #[test]
    fn adding_stops_at_the_cap() {
        let mut eq = ParametricEq::default();
        for _ in 0..20 {
            eq = eq.with_point_added(EqPoint::default());
        }
        assert_eq!(eq.points.len(), ParametricEq::MAX_POINTS);
    }

    #[test]
    fn removing_the_last_point_does_nothing() {
        let eq = ParametricEq::default();
        assert_eq!(eq.points.len(), 1);
        let still_there = eq.clone().with_point_removed(0);
        assert_eq!(still_there, eq, "the floor of one point must hold");
    }

    #[test]
    fn removing_an_out_of_range_index_does_nothing() {
        let eq = ParametricEq::default().with_point_added(EqPoint::default());
        let unchanged = eq.clone().with_point_removed(99);
        assert_eq!(unchanged, eq);
    }

    #[test]
    fn updating_replaces_and_clamps_the_point_at_that_index() {
        let eq = ParametricEq::default();
        let updated = eq.with_point_updated(
            0,
            EqPoint::new(BandKind::LowPass, 99_000.0, 0.0, 0.707, true),
        );
        assert_eq!(updated.points[0].kind, BandKind::LowPass);
        assert_eq!(updated.points[0].frequency_hz, EqPoint::MAX_FREQUENCY_HZ);
    }

    #[test]
    fn updating_an_out_of_range_index_does_nothing() {
        let eq = ParametricEq::default();
        let unchanged = eq.clone().with_point_updated(5, EqPoint::default());
        assert_eq!(unchanged, eq);
    }

    #[test]
    fn a_single_disabled_point_is_flat_and_an_enabled_low_pass_is_not() {
        let mut eq = ParametricEq::new([EqPoint::new(BandKind::Peak, 1_000.0, 6.0, 1.41, false)]);
        assert!(eq.is_flat());
        eq = eq.with_point_added(EqPoint::new(BandKind::LowPass, 8_000.0, 0.0, 0.707, true));
        assert!(!eq.is_flat());
    }
}
