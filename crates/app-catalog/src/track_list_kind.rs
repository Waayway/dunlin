use crate::{SortField, TrackListId};

/// Which kind of track list a sort menu is for. Two things depend on it: which fields
/// the rows actually carry data for, and what the list's own order is called.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrackListKind {
    Album,
    Playlist,
    /// The collection page's favorite tracks.
    Favorites,
    /// The history page's "Recently played".
    History,
}

impl TrackListKind {
    /// The fields this kind of list offers, in menu order. Offering a field whose data
    /// is missing everywhere would be a menu row that does nothing, so each kind lists
    /// only what its rows carry:
    ///
    /// - an album's tracks all share one album and one release date, and carry no
    ///   per-entry "added" date, so those three are left out;
    /// - a history row is a local play: it has no popularity or release year with it
    ///   (`Play` stores what a row needs to render and re-play, nothing more), and its
    ///   "date added" is when it was played.
    pub fn fields(self) -> &'static [SortField] {
        match self {
            TrackListKind::Album => &[
                SortField::Title,
                SortField::Artist,
                SortField::Duration,
                SortField::Popularity,
            ],
            TrackListKind::Playlist | TrackListKind::Favorites => &[
                SortField::Title,
                SortField::Artist,
                SortField::Album,
                SortField::Duration,
                SortField::DateAdded,
                SortField::ReleaseDate,
                SortField::Popularity,
            ],
            TrackListKind::History => &[
                SortField::DateAdded,
                SortField::Title,
                SortField::Artist,
                SortField::Album,
                SortField::Duration,
            ],
        }
    }

    pub fn offers(self, field: SortField) -> bool {
        self.fields().contains(&field)
    }

    /// What this list's unsorted order is called, for the menu row that returns to it.
    pub fn own_order_label(self) -> &'static str {
        match self {
            TrackListKind::Album => "Album order",
            TrackListKind::Playlist => "Playlist order",
            TrackListKind::Favorites => "Collection order",
            TrackListKind::History => "Most recent first",
        }
    }

    /// The label this list shows for `field`. Only the history page differs: its
    /// per-row date is when the track was played, not when it was added to anything.
    pub fn field_label(self, field: SortField) -> &'static str {
        match (self, field) {
            (TrackListKind::History, SortField::DateAdded) => "Date played",
            _ => field.label(),
        }
    }

    /// The settings key for one list of this kind. `key` is the playlist/album id; the
    /// lists there is only ever one of pass an empty string, so favorites and history
    /// each remember exactly one choice.
    pub fn list_id(self, key: &str) -> TrackListId {
        let prefix = match self {
            TrackListKind::Album => "album",
            TrackListKind::Playlist => "playlist",
            TrackListKind::Favorites => "favorites",
            TrackListKind::History => "history",
        };
        if key.is_empty() {
            TrackListId::new(prefix)
        } else {
            TrackListId::new(format!("{prefix}:{key}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [TrackListKind; 4] = [
        TrackListKind::Album,
        TrackListKind::Playlist,
        TrackListKind::Favorites,
        TrackListKind::History,
    ];

    #[test]
    fn every_kind_offers_at_least_a_title_and_a_duration() {
        for kind in ALL {
            assert!(kind.offers(SortField::Title), "{kind:?}");
            assert!(kind.offers(SortField::Duration), "{kind:?}");
        }
    }

    #[test]
    fn no_kind_lists_a_field_twice() {
        for kind in ALL {
            let mut seen = Vec::new();
            for field in kind.fields() {
                assert!(!seen.contains(field), "{kind:?} lists {field:?} twice");
                seen.push(*field);
            }
        }
    }

    #[test]
    fn an_album_does_not_offer_the_fields_its_rows_all_share() {
        let album = TrackListKind::Album;
        assert!(!album.offers(SortField::Album));
        assert!(!album.offers(SortField::ReleaseDate));
        assert!(!album.offers(SortField::DateAdded));
    }

    #[test]
    fn history_calls_the_date_what_it_is() {
        assert_eq!(
            TrackListKind::History.field_label(SortField::DateAdded),
            "Date played"
        );
        assert_eq!(
            TrackListKind::Favorites.field_label(SortField::DateAdded),
            "Date added"
        );
    }

    #[test]
    fn every_kind_has_its_own_order_label() {
        let mut labels = Vec::new();
        for kind in ALL {
            let label = kind.own_order_label();
            assert!(!label.is_empty());
            assert!(!labels.contains(&label), "{label} is used twice");
            labels.push(label);
        }
    }

    #[test]
    fn list_ids_are_namespaced_by_kind() {
        assert_eq!(
            TrackListKind::Album.list_id("123").as_str(),
            "album:123",
            "two lists must not share one remembered choice"
        );
        assert_eq!(
            TrackListKind::Playlist.list_id("123").as_str(),
            "playlist:123"
        );
        assert_eq!(TrackListKind::Favorites.list_id("").as_str(), "favorites");
        assert_eq!(TrackListKind::History.list_id("").as_str(), "history");
    }
}
