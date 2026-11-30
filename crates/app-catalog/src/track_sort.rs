use serde::{Deserialize, Serialize};

use crate::{SortDirection, SortField};

/// One list's ordering: a field and a direction, or `None` for "leave the list in the
/// order it arrived in" — an album's own track order, a playlist's own order, the
/// newest-first order the history query already returns. That default is not the same as
/// any field: a playlist's order is the owner's, and no sort key reproduces it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackSort {
    pub field: Option<SortField>,
    pub direction: SortDirection,
}

impl TrackSort {
    /// The list's own order.
    pub const NONE: Self = Self {
        field: None,
        direction: SortDirection::Ascending,
    };

    /// `field`, pointing the way that field reads best the first time it is picked
    /// ([`SortField::natural_direction`]).
    pub fn by(field: SortField) -> Self {
        Self {
            field: Some(field),
            direction: field.natural_direction(),
        }
    }

    pub fn is_none(self) -> bool {
        self.field.is_none()
    }

    /// What picking `field` in a sort menu should do: the first pick takes the field's
    /// natural direction, picking the field that is already active flips it. This is the
    /// one behaviour every sort menu in the app shares, so it lives here rather than in
    /// the UI.
    pub fn toggled(self, field: SortField) -> Self {
        if self.field == Some(field) {
            Self {
                field: Some(field),
                direction: self.direction.flipped(),
            }
        } else {
            Self::by(field)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_the_lists_own_order() {
        assert_eq!(TrackSort::default(), TrackSort::NONE);
        assert!(TrackSort::default().is_none());
    }

    #[test]
    fn a_name_field_starts_ascending_and_a_date_field_starts_descending() {
        assert_eq!(
            TrackSort::by(SortField::Title).direction,
            SortDirection::Ascending
        );
        assert_eq!(
            TrackSort::by(SortField::DateAdded).direction,
            SortDirection::Descending
        );
    }

    #[test]
    fn picking_the_active_field_again_flips_the_direction() {
        let sort = TrackSort::by(SortField::Title);
        let flipped = sort.toggled(SortField::Title);
        assert_eq!(flipped.field, Some(SortField::Title));
        assert_eq!(flipped.direction, SortDirection::Descending);
        assert_eq!(flipped.toggled(SortField::Title), sort);
    }

    #[test]
    fn picking_another_field_starts_from_that_fields_natural_direction() {
        let sort = TrackSort::by(SortField::Title).toggled(SortField::Title);
        assert_eq!(
            sort.toggled(SortField::Popularity),
            TrackSort::by(SortField::Popularity)
        );
    }

    #[test]
    fn round_trips_through_json_and_an_empty_object_is_the_default() {
        let sort = TrackSort::by(SortField::Duration);
        let text = serde_json::to_string(&sort).unwrap();
        assert_eq!(serde_json::from_str::<TrackSort>(&text).unwrap(), sort);
        assert_eq!(
            serde_json::from_str::<TrackSort>("{}").unwrap(),
            TrackSort::NONE
        );
    }
}
