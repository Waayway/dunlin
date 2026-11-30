use std::collections::BTreeMap;

use app_catalog::{TrackListId, TrackSort};
use serde::{Deserialize, Serialize};

/// The sort each track list was last left in, keyed by
/// [`app_catalog::TrackListKind::list_id`]. Remembered per list, not globally: the owner
/// sorting one playlist by duration must not reorder every other list.
///
/// A `BTreeMap` rather than a `HashMap` so the settings file comes out in a stable key
/// order and a diff of it stays readable. Lists left in their own order are not stored
/// at all (see [`TrackSorts::sanitize`]), so the map only grows for lists that were
/// actually sorted.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TrackSorts(BTreeMap<String, TrackSort>);

impl TrackSorts {
    /// What `list` is sorted by, or [`TrackSort::NONE`] for a list nobody has sorted.
    pub fn get(&self, list: &TrackListId) -> TrackSort {
        self.0
            .get(list.as_str())
            .copied()
            .unwrap_or(TrackSort::NONE)
    }

    /// Remembers `sort` for `list`. Going back to the list's own order forgets the
    /// entry rather than storing "no sort", so a settings file does not collect a row
    /// per list ever visited.
    pub fn set(&mut self, list: &TrackListId, sort: TrackSort) {
        if sort.is_none() {
            self.0.remove(list.as_str());
        } else {
            self.0.insert(list.as_str().to_string(), sort);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Drops what a hand-edited (or older) file could hold and the rest of the app
    /// cannot act on: an empty key matches no list, and a stored "no sort" is what
    /// [`TrackSorts::set`] already represents by absence.
    pub fn sanitize(&mut self) {
        self.0
            .retain(|key, sort| !key.trim().is_empty() && !sort.is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_catalog::{SortDirection, SortField, TrackListKind};

    fn favorites() -> TrackListId {
        TrackListKind::Favorites.list_id("")
    }

    #[test]
    fn an_unsorted_list_has_no_sort() {
        let sorts = TrackSorts::default();
        assert_eq!(sorts.get(&favorites()), TrackSort::NONE);
        assert!(sorts.is_empty());
    }

    #[test]
    fn each_list_remembers_its_own_choice() {
        let mut sorts = TrackSorts::default();
        let one = TrackListKind::Playlist.list_id("abc");
        let two = TrackListKind::Playlist.list_id("def");
        sorts.set(&one, TrackSort::by(SortField::Duration));
        sorts.set(&two, TrackSort::by(SortField::Title));
        assert_eq!(sorts.get(&one), TrackSort::by(SortField::Duration));
        assert_eq!(sorts.get(&two), TrackSort::by(SortField::Title));
        assert_eq!(sorts.get(&favorites()), TrackSort::NONE);
        assert_eq!(sorts.len(), 2);
    }

    #[test]
    fn going_back_to_the_lists_own_order_forgets_the_entry() {
        let mut sorts = TrackSorts::default();
        sorts.set(&favorites(), TrackSort::by(SortField::Popularity));
        sorts.set(&favorites(), TrackSort::NONE);
        assert!(sorts.is_empty());
        assert_eq!(sorts.get(&favorites()), TrackSort::NONE);
    }

    #[test]
    fn sanitize_drops_entries_no_list_can_use() {
        let mut sorts: TrackSorts = serde_json::from_str(
            r#"{
                "": {"field": "title", "direction": "ascending"},
                "   ": {"field": "title", "direction": "ascending"},
                "favorites": {"field": null, "direction": "ascending"},
                "playlist:abc": {"field": "album", "direction": "descending"}
            }"#,
        )
        .unwrap();
        sorts.sanitize();
        assert_eq!(sorts.len(), 1);
        assert_eq!(
            sorts.get(&TrackListKind::Playlist.list_id("abc")),
            TrackSort {
                field: Some(SortField::Album),
                direction: SortDirection::Descending,
            }
        );
    }

    #[test]
    fn serializes_as_a_plain_map_of_list_id_to_sort() {
        let mut sorts = TrackSorts::default();
        sorts.set(&favorites(), TrackSort::by(SortField::DateAdded));
        let text = serde_json::to_string(&sorts).unwrap();
        assert_eq!(
            text,
            r#"{"favorites":{"field":"date_added","direction":"descending"}}"#
        );
        assert_eq!(serde_json::from_str::<TrackSorts>(&text).unwrap(), sorts);
    }
}
