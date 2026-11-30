use serde::{Deserialize, Serialize};

/// What a track list can be ordered by.
///
/// Serialized by name, not by index, so a future variant in the middle cannot silently
/// change what a saved choice means (`Settings` keeps one of these per list id).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortField {
    Title,
    Artist,
    Album,
    Duration,
    /// When the row joined the list it came from: the favorite's `created`, a playlist
    /// entry's `dateAdded`, or — on the history page — when the track was played.
    DateAdded,
    /// The release year of the album the track is on, for the lists that mix albums.
    ReleaseDate,
    /// TIDAL's own 0-100 popularity score for the track.
    Popularity,
}

impl SortField {
    /// Every field, in the order a sort menu lists them. A list only offers the subset
    /// its rows carry data for ([`crate::TrackListKind::fields`]).
    pub const ALL: [SortField; 7] = [
        SortField::Title,
        SortField::Artist,
        SortField::Album,
        SortField::Duration,
        SortField::DateAdded,
        SortField::ReleaseDate,
        SortField::Popularity,
    ];

    /// The menu label, for the lists where the plain name is right. The history page
    /// renames one of them, so the label a page actually shows comes from
    /// [`crate::TrackListKind::field_label`].
    pub fn label(self) -> &'static str {
        match self {
            SortField::Title => "Title",
            SortField::Artist => "Artist",
            SortField::Album => "Album",
            SortField::Duration => "Duration",
            SortField::DateAdded => "Date added",
            SortField::ReleaseDate => "Release date",
            SortField::Popularity => "Popularity",
        }
    }

    /// Which way round this field reads best the first time it is picked: names go A to
    /// Z, but "date added" and "popularity" are only ever asked for newest-first and
    /// most-popular-first.
    pub fn natural_direction(self) -> crate::SortDirection {
        match self {
            SortField::Title | SortField::Artist | SortField::Album | SortField::Duration => {
                crate::SortDirection::Ascending
            }
            SortField::DateAdded | SortField::ReleaseDate | SortField::Popularity => {
                crate::SortDirection::Descending
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_field_is_in_all_exactly_once() {
        for field in SortField::ALL {
            assert_eq!(
                SortField::ALL
                    .iter()
                    .filter(|other| **other == field)
                    .count(),
                1,
                "{field:?} is listed more than once"
            );
        }
        assert_eq!(SortField::ALL.len(), 7);
    }

    #[test]
    fn every_field_has_a_label() {
        for field in SortField::ALL {
            assert!(!field.label().is_empty());
        }
    }

    #[test]
    fn serializes_by_name() {
        assert_eq!(
            serde_json::to_string(&SortField::DateAdded).unwrap(),
            "\"date_added\""
        );
        assert_eq!(
            serde_json::from_str::<SortField>("\"release_date\"").unwrap(),
            SortField::ReleaseDate
        );
    }
}
