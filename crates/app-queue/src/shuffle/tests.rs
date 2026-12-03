mod distribution;
mod fixtures;
mod libraries;
mod metric_helpers;
mod metrics_report;
mod spacing;

use app_core::{ArtistId, ShuffleMode, TrackId};

use fixtures::{albums, artists, ids, is_permutation_of, library, queue, singles, track};

use super::{next_seed, shuffle_order, shuffle_order_from};

/// Every mode that actually shuffles — the three the button cycles through.
const SHUFFLES: [ShuffleMode; 3] = [
    ShuffleMode::Tracks,
    ShuffleMode::AlbumRuns,
    ShuffleMode::ArtistRuns,
];

/// Enough seeds to catch an order that only holds for a lucky one, cheap enough to run
/// on every `cargo test`.
const SEEDS: std::ops::Range<u64> = 0..200;

#[test]
fn every_track_plays_exactly_once_per_cycle_in_every_mode() {
    let tracks = library(5, 4);
    for mode in SHUFFLES {
        for seed in SEEDS {
            let order = shuffle_order(&tracks, mode, seed, None);
            assert_eq!(order.len(), tracks.len(), "{mode:?} seed {seed}");
            assert!(
                is_permutation_of(&order, &tracks),
                "{mode:?} seed {seed} must play every track exactly once"
            );
        }
    }
}

#[test]
fn no_track_comes_round_twice_within_a_cycle() {
    let tracks = library(6, 3);
    for mode in SHUFFLES {
        for seed in SEEDS {
            let mut seen = ids(&shuffle_order(&tracks, mode, seed, None));
            seen.sort_unstable();
            let unique = {
                let mut unique = seen.clone();
                unique.dedup();
                unique
            };
            assert_eq!(seen, unique, "{mode:?} seed {seed} repeated a track");
        }
    }
}

#[test]
fn the_same_seed_orders_the_same_way_and_other_seeds_do_not() {
    let tracks = library(8, 3);
    for mode in SHUFFLES {
        assert_eq!(
            ids(&shuffle_order(&tracks, mode, 12_345, None)),
            ids(&shuffle_order(&tracks, mode, 12_345, None)),
            "{mode:?} must be reproducible from its seed"
        );
        let orders: Vec<Vec<String>> = (0..20)
            .map(|seed| ids(&shuffle_order(&tracks, mode, seed, None)))
            .collect();
        let mut unique = orders.clone();
        unique.sort();
        unique.dedup();
        assert!(
            unique.len() > 1,
            "{mode:?} must not produce one fixed order for every seed"
        );
    }
}

#[test]
fn shuffle_off_hands_back_the_order_it_was_given() {
    let tracks = library(3, 3);
    assert_eq!(
        ids(&shuffle_order(&tracks, ShuffleMode::Off, 99, None)),
        ids(&tracks)
    );
    assert_eq!(
        ids(&shuffle_order_from(
            &tracks,
            ShuffleMode::Off,
            99,
            &TrackId::new("album-B-2")
        )),
        ids(&tracks)
    );
}

#[test]
fn album_runs_keep_each_album_whole_and_in_album_order() {
    // Deliberately interleaved and out of track order on the way in: the run has to be
    // rebuilt, not merely preserved.
    let tracks = queue(&[
        ("x", "one", 2),
        ("y", "two", 3),
        ("x", "one", 1),
        ("y", "two", 1),
        ("x", "one", 3),
        ("y", "two", 2),
    ]);
    for seed in SEEDS {
        let order = shuffle_order(&tracks, ShuffleMode::AlbumRuns, seed, None);
        let played = albums(&order);
        let mut blocks: Vec<&String> = Vec::new();
        for album in &played {
            if blocks.last() != Some(&album) {
                blocks.push(album);
            }
        }
        let mut unique = blocks.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(
            blocks.len(),
            unique.len(),
            "seed {seed} split an album into two runs: {played:?}"
        );
        let numbers: Vec<u32> = order.iter().map(|t| t.track_number).collect();
        assert!(
            numbers.chunks(3).all(|chunk| chunk == [1, 2, 3]),
            "seed {seed} played an album out of order: {numbers:?}"
        );
    }
}

#[test]
fn artist_runs_keep_everything_by_one_artist_together() {
    // Two artists, two albums each, scattered on the way in.
    let tracks = queue(&[
        ("x", "one", 1),
        ("y", "three", 1),
        ("x", "two", 1),
        ("y", "four", 1),
        ("x", "one", 2),
        ("y", "three", 2),
    ]);
    for seed in SEEDS {
        let order = shuffle_order(&tracks, ShuffleMode::ArtistRuns, seed, None);
        let played = artists(&order);
        let switches = played.windows(2).filter(|pair| pair[0] != pair[1]).count();
        assert_eq!(
            switches, 1,
            "seed {seed} left an artist's run broken up: {played:?}"
        );
    }
}

#[test]
fn a_track_shuffle_breaks_albums_up_rather_than_keeping_them() {
    // The counterpart to the two tests above: `Tracks` must *not* accidentally keep
    // runs together (which is what a mode that silently fell back to album runs, or an
    // order that barely moved, would look like).
    let tracks = library(4, 4);
    let kept = SEEDS
        .filter(|seed| {
            let order = shuffle_order(&tracks, ShuffleMode::Tracks, *seed, None);
            albums(&order)
                .windows(2)
                .all(|pair| pair.first() == pair.last())
        })
        .count();
    assert_eq!(kept, 0, "a track shuffle kept whole albums together");
}

#[test]
fn the_track_that_is_playing_stays_first_when_shuffle_is_turned_on() {
    let tracks = library(5, 4);
    for mode in SHUFFLES {
        for track in &tracks {
            let order = shuffle_order_from(&tracks, mode, 7, &track.id);
            assert_eq!(
                order.first().map(|first| &first.id),
                Some(&track.id),
                "{mode:?} must not restart the queue on another track"
            );
            assert!(is_permutation_of(&order, &tracks));
        }
    }
}

#[test]
fn a_current_track_that_is_not_in_the_queue_is_ignored() {
    let tracks = library(3, 2);
    let order = shuffle_order_from(&tracks, ShuffleMode::Tracks, 5, &TrackId::new("not-here"));
    assert!(is_permutation_of(&order, &tracks));
}

#[test]
fn turning_album_runs_on_mid_album_plays_on_from_there_and_wraps() {
    let tracks = queue(&[
        ("x", "one", 1),
        ("x", "one", 2),
        ("x", "one", 3),
        ("x", "one", 4),
        ("y", "two", 1),
        ("y", "two", 2),
    ]);
    let order = shuffle_order_from(&tracks, ShuffleMode::AlbumRuns, 3, &TrackId::new("one-3"));
    assert_eq!(
        ids(&order)[..4],
        ["one-3", "one-4", "one-1", "one-2"],
        "the album should finish, then pick up what came before the current track"
    );
}

#[test]
fn the_artist_that_just_played_is_kept_off_the_front_when_the_queue_allows_it() {
    let mut tracks = singles("x", 1);
    tracks.extend(singles("y", 3));
    for seed in SEEDS {
        let order = shuffle_order(
            &tracks,
            ShuffleMode::Tracks,
            seed,
            Some(&ArtistId::new("y")),
        );
        assert_eq!(
            order.first().map(|first| first.artist_id.to_string()),
            Some("x".to_string()),
            "seed {seed} followed an artist with itself although another was waiting"
        );
    }
}

#[test]
fn an_empty_or_single_track_queue_is_handled_without_a_special_case() {
    for mode in SHUFFLES {
        assert!(shuffle_order(&[], mode, 1, None).is_empty());
        let one = vec![track("x", "one", 1)];
        assert_eq!(ids(&shuffle_order(&one, mode, 1, None)), ids(&one));
        assert_eq!(
            ids(&shuffle_order_from(&one, mode, 1, &one[0].id)),
            ids(&one)
        );
        // The only artist there is also the one that just played: it has to go anyway.
        assert_eq!(
            ids(&shuffle_order(&one, mode, 1, Some(&ArtistId::new("x")))),
            ids(&one)
        );
    }
}

#[test]
fn a_fresh_cycle_runs_on_a_fresh_seed_and_so_in_a_fresh_order() {
    let tracks = library(10, 2);
    let first = 42;
    let second = next_seed(first);
    assert_ne!(
        ids(&shuffle_order(&tracks, ShuffleMode::Tracks, first, None)),
        ids(&shuffle_order(&tracks, ShuffleMode::Tracks, second, None)),
        "the cycle after this one must not replay the same order"
    );
}
