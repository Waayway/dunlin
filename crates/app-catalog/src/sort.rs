use std::cmp::Ordering;

use crate::{SortDirection, SortField, Sortable, TrackSort};

/// Orders `items` by `sort`, in place. A `sort` with no field leaves the slice exactly
/// as it is — the list's own order is not a key, it is the absence of one.
///
/// Three guarantees the whole app leans on:
///
/// - **a permutation**: nothing is added, dropped or changed, only moved;
/// - **stable**: rows that compare equal all the way down (same key *and* same id — the
///   same track twice in a playlist) keep the order they arrived in, because the field
///   key is compared first and the row id second, with a stable `sort_by` underneath;
/// - **deterministic**: two lists holding the same rows come out in the same order, no
///   matter what order they went in, because the id tie-break leaves no pair of
///   distinct rows "equal".
///
/// The direction applies to the field only; the id tie-break always runs ascending, so
/// flipping the direction of a field full of equal values (every track in an album has
/// the same release year) does not shuffle the rows around with it.
pub fn sort_in_place<T: Sortable>(items: &mut [T], sort: TrackSort) {
    let Some(field) = sort.field else {
        return;
    };
    items.sort_by(|left, right| {
        let keys = compare_field(left, right, field);
        let ordered = match sort.direction {
            SortDirection::Ascending => keys,
            SortDirection::Descending => keys.reverse(),
        };
        ordered.then_with(|| compare_text(left.sort_id(), right.sort_id()))
    });
}

/// [`sort_in_place`] for a list a page is about to render: takes the vector it already
/// cloned out of its `Loadable` and hands it back ordered.
pub fn sorted<T: Sortable>(mut items: Vec<T>, sort: TrackSort) -> Vec<T> {
    sort_in_place(&mut items, sort);
    items
}

fn compare_field<T: Sortable>(left: &T, right: &T, field: SortField) -> Ordering {
    match field {
        SortField::Title => compare_text(left.sort_title(), right.sort_title()),
        SortField::Artist => compare_text(left.sort_artist(), right.sort_artist()),
        SortField::Album => compare_text(left.sort_album(), right.sort_album()),
        SortField::Duration => left.sort_duration_secs().cmp(&right.sort_duration_secs()),
        SortField::DateAdded => left.sort_added_at().cmp(&right.sort_added_at()),
        SortField::ReleaseDate => left.sort_release_year().cmp(&right.sort_release_year()),
        SortField::Popularity => left.sort_popularity().cmp(&right.sort_popularity()),
    }
}

/// Case-insensitive, allocation-free text order: "amber" and "Amber" belong next to each
/// other in a track list, and `str`'s own `Ord` would put every capital letter first.
/// Lowercases per character rather than per string so non-ASCII names ("Ólafur") are
/// folded too, which `eq_ignore_ascii_case` would not do.
///
/// A real collation (ICU) is a different, much larger decision; this is the same
/// "lowercase and compare" the rest of the app already uses for its filters.
fn compare_text(left: &str, right: &str) -> Ordering {
    left.chars()
        .flat_map(char::to_lowercase)
        .cmp(right.chars().flat_map(char::to_lowercase))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A row with every sort key set by hand plus a `seq` the sort model cannot see, so
    /// a test can tell "stayed in input order" from "happened to land there".
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct Row {
        id: String,
        title: String,
        artist: String,
        album: String,
        duration: u64,
        added_at: Option<u64>,
        release_year: Option<u16>,
        popularity: u32,
        seq: usize,
    }

    impl Row {
        fn new(id: &str, seq: usize) -> Self {
            Self {
                id: id.to_string(),
                title: String::new(),
                artist: String::new(),
                album: String::new(),
                duration: 0,
                added_at: None,
                release_year: None,
                popularity: 0,
                seq,
            }
        }
    }

    impl Sortable for Row {
        fn sort_title(&self) -> &str {
            &self.title
        }
        fn sort_artist(&self) -> &str {
            &self.artist
        }
        fn sort_album(&self) -> &str {
            &self.album
        }
        fn sort_duration_secs(&self) -> u64 {
            self.duration
        }
        fn sort_added_at(&self) -> Option<u64> {
            self.added_at
        }
        fn sort_release_year(&self) -> Option<u16> {
            self.release_year
        }
        fn sort_popularity(&self) -> u32 {
            self.popularity
        }
        fn sort_id(&self) -> &str {
            &self.id
        }
    }

    /// A deterministic 64-bit xorshift. The property tests below need pseudo-random
    /// inputs that are the same on every machine and every run (a failure has to be
    /// reproducible, and `cargo test` may not depend on the clock); a generator this
    /// small is cheaper than taking on a property-testing dependency for it.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        fn below(&mut self, limit: u64) -> u64 {
            self.next() % limit
        }
    }

    /// `count` rows whose keys collide a lot on purpose (five titles, three artists,
    /// four albums, duplicate durations and dates), because collisions are where
    /// stability and the id tie-break are decided.
    fn rows(seed: u64, count: usize) -> Vec<Row> {
        const TITLES: [&str; 5] = ["Amber", "amber", "Halflight", "", "Zenith"];
        const ARTISTS: [&str; 3] = ["Nova Fenwick", "nova fenwick", "Ólafur"];
        const ALBUMS: [&str; 4] = ["Amber Static", "Low Tide Radio", "", "Paper Weather"];
        let mut rng = Rng(seed);
        (0..count)
            .map(|seq| Row {
                id: format!("track-{:03}", rng.below(1_000)),
                title: TITLES[rng.below(TITLES.len() as u64) as usize].to_string(),
                artist: ARTISTS[rng.below(ARTISTS.len() as u64) as usize].to_string(),
                album: ALBUMS[rng.below(ALBUMS.len() as u64) as usize].to_string(),
                duration: rng.below(4) * 60,
                added_at: match rng.below(4) {
                    0 => None,
                    other => Some(1_700_000_000 + other * 86_400),
                },
                release_year: match rng.below(3) {
                    0 => None,
                    other => Some(2020 + other as u16),
                },
                popularity: rng.below(3) as u32,
                seq,
            })
            .collect()
    }

    fn every_sort() -> Vec<TrackSort> {
        let mut sorts = vec![TrackSort::NONE];
        for field in SortField::ALL {
            let ascending = TrackSort {
                field: Some(field),
                direction: SortDirection::Ascending,
            };
            sorts.push(ascending);
            sorts.push(TrackSort {
                field: Some(field),
                direction: SortDirection::Descending,
            });
        }
        sorts
    }

    fn sorted_ids(rows: &[Row]) -> Vec<(String, usize)> {
        rows.iter().map(|row| (row.id.clone(), row.seq)).collect()
    }

    #[test]
    fn no_field_leaves_the_list_untouched() {
        let input = rows(1, 40);
        assert_eq!(sorted(input.clone(), TrackSort::NONE), input);
    }

    /// Property: every sort is a permutation of its input.
    #[test]
    fn sorting_only_moves_rows() {
        for seed in 1..40 {
            let input = rows(seed, 30);
            for sort in every_sort() {
                let output = sorted(input.clone(), sort);
                assert_eq!(output.len(), input.len(), "{sort:?} changed the row count");
                let mut before: Vec<usize> = input.iter().map(|row| row.seq).collect();
                let mut after: Vec<usize> = output.iter().map(|row| row.seq).collect();
                before.sort_unstable();
                after.sort_unstable();
                assert_eq!(before, after, "{sort:?} did not return the same rows");
            }
        }
    }

    /// Property: rows that are equal all the way down (same key, same id) keep the
    /// order they arrived in.
    #[test]
    fn rows_that_compare_equal_keep_their_input_order() {
        for seed in 1..40 {
            let input = rows(seed, 30);
            for sort in every_sort() {
                let output = sorted(input.clone(), sort);
                for pair in output.windows(2) {
                    if pair[0].id == pair[1].id {
                        assert!(
                            pair[0].seq < pair[1].seq,
                            "{sort:?} reordered two equal rows: {:?} before {:?}",
                            pair[0],
                            pair[1]
                        );
                    }
                }
            }
        }
    }

    /// Property: the result depends on the rows and the sort, not on the order the rows
    /// came in — the id tie-break is what buys this.
    #[test]
    fn the_same_rows_in_a_different_order_sort_the_same_way() {
        for seed in 1..40 {
            let input = rows(seed, 30);
            let mut shuffled = input.clone();
            shuffled.reverse();
            for sort in every_sort() {
                if sort.is_none() {
                    continue;
                }
                let from_input = sorted(input.clone(), sort);
                let from_shuffled = sorted(shuffled.clone(), sort);
                assert_eq!(
                    from_input
                        .iter()
                        .map(|row| row.id.clone())
                        .collect::<Vec<_>>(),
                    from_shuffled
                        .iter()
                        .map(|row| row.id.clone())
                        .collect::<Vec<_>>(),
                    "{sort:?} depends on the input order"
                );
            }
        }
    }

    /// Property: sorting an already-sorted list changes nothing.
    #[test]
    fn sorting_twice_is_sorting_once() {
        for seed in 1..40 {
            for sort in every_sort() {
                let once = sorted(rows(seed, 30), sort);
                let twice = sorted(once.clone(), sort);
                assert_eq!(
                    sorted_ids(&twice),
                    sorted_ids(&once),
                    "{sort:?} is unstable"
                );
            }
        }
    }

    /// Property: the field's own key really is ordered, in both directions.
    #[test]
    fn each_field_comes_out_in_order() {
        for seed in 1..20 {
            for field in SortField::ALL {
                for direction in [SortDirection::Ascending, SortDirection::Descending] {
                    let output = sorted(
                        rows(seed, 30),
                        TrackSort {
                            field: Some(field),
                            direction,
                        },
                    );
                    for pair in output.windows(2) {
                        let keys = compare_field(&pair[0], &pair[1], field);
                        let wanted = match direction {
                            SortDirection::Ascending => Ordering::Greater,
                            SortDirection::Descending => Ordering::Less,
                        };
                        assert_ne!(keys, wanted, "{field:?} {direction:?} is out of order");
                    }
                }
            }
        }
    }

    #[test]
    fn titles_sort_without_capitals_jumping_the_queue() {
        let mut rows = vec![
            Row {
                title: "zenith".to_string(),
                ..Row::new("c", 0)
            },
            Row {
                title: "Amber".to_string(),
                ..Row::new("a", 1)
            },
            Row {
                title: "bloom".to_string(),
                ..Row::new("b", 2)
            },
        ];
        sort_in_place(&mut rows, TrackSort::by(SortField::Title));
        assert_eq!(
            rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
            vec!["a", "b", "c"]
        );
    }

    #[test]
    fn equal_keys_are_broken_by_id_not_by_input_order() {
        let mut rows = vec![Row::new("track-9", 0), Row::new("track-1", 1)];
        sort_in_place(&mut rows, TrackSort::by(SortField::Title));
        assert_eq!(
            rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
            vec!["track-1", "track-9"]
        );
    }

    #[test]
    fn unknown_dates_sort_before_known_ones_ascending() {
        let mut rows = vec![
            Row {
                added_at: Some(10),
                ..Row::new("a", 0)
            },
            Row {
                added_at: None,
                ..Row::new("b", 1)
            },
        ];
        sort_in_place(
            &mut rows,
            TrackSort {
                field: Some(SortField::DateAdded),
                direction: SortDirection::Ascending,
            },
        );
        assert_eq!(
            rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
            vec!["b", "a"],
            "an unknown date is the lowest value, so newest-first puts it last"
        );
    }
}
