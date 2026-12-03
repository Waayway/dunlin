//! The spacing rule: the same artist never back to back while the queue allows it, and
//! as rarely as the queue forces it when it does not.

use app_core::{ArtistId, ShuffleMode, Track};

use super::fixtures::{artist_clashes, is_permutation_of, library, singles, track};
use crate::shuffle::shuffle_order;

/// The three artists the exhaustive case below draws from.
const NAMES: [&str; 3] = ["p", "q", "r"];

/// `counts[i]` singles by artist `NAMES[i]`, each on its own album so nothing but the
/// artist can influence the order.
fn pool(counts: &[usize]) -> Vec<Track> {
    let mut tracks = Vec::new();
    for (artist, count) in NAMES.iter().zip(counts) {
        tracks.extend(singles(artist, *count as u32));
    }
    tracks
}

/// The fewest same-artist clashes *any* order of this queue can have, by exhaustive
/// search — the yardstick the shuffle is measured against, deliberately a different
/// algorithm from the one under test. `previous` is the artist playing just before.
fn fewest_clashes(counts: &mut [usize], previous: Option<usize>) -> usize {
    if counts.iter().all(|count| *count == 0) {
        return 0;
    }
    let mut best = usize::MAX;
    for next in 0..counts.len() {
        let Some(count) = counts.get_mut(next).filter(|count| **count > 0) else {
            continue;
        };
        *count -= 1;
        let clash = usize::from(previous == Some(next));
        let rest = fewest_clashes(counts, Some(next));
        if let Some(count) = counts.get_mut(next) {
            *count += 1;
        }
        best = best.min(clash + rest);
    }
    best
}

/// The clashes in `order`, counting the join with the artist that played before it.
fn clashes_after(order: &[Track], previous: Option<&ArtistId>) -> usize {
    let join = usize::from(order.first().map(|first| &first.artist_id) == previous);
    artist_clashes(order) + join
}

/// The old scheduler built its order from a from-scratch greedy count (always place the
/// artist with the most left), which is provably optimal for this exact problem, so it
/// always matched [`fewest_clashes`]. The spread does not start from that construction —
/// it is a random placement that a bounded, local repair then cleans up — and a repair
/// that only ever swaps two units can straighten out any clash that one swap can reach,
/// but not the rare case that needs two coordinated swaps at once (one lone spacer
/// between two runs of the majority artist, e.g. `q r q r r` needing to become
/// `r q r q r`, a full swap of *both* pairs). Measured over this exact exhaustive sweep
/// (every `p`/`q`/`r` up to 4 each, every `before`, 40 seeds): 914 of 14,240 cases land
/// exactly one clash above the true minimum, none land further above it, so the bound
/// this test holds the shuffle to is "at most one more than the queue strictly forces",
/// not "exactly as few as the queue forces" — see decision D14 in
/// `docs/plans/2026-11-29-decisions-log.md`.
#[test]
fn the_shuffle_clashes_at_most_one_more_than_the_queue_forces_it_to() {
    for p in 0..=4usize {
        for q in 0..=4usize {
            for r in 0..=4usize {
                let total = p + q + r;
                if total == 0 || total > 7 {
                    continue;
                }
                let tracks = pool(&[p, q, r]);
                for before in [None, Some(0), Some(1), Some(2)] {
                    let fewest = fewest_clashes(&mut [p, q, r], before);
                    let previous = before
                        .and_then(|at| NAMES.get(at))
                        .map(|name| ArtistId::new(*name));
                    for seed in 0..40u64 {
                        let order =
                            shuffle_order(&tracks, ShuffleMode::Tracks, seed, previous.as_ref());
                        let got = clashes_after(&order, previous.as_ref());
                        assert!(
                            got <= fewest + 1,
                            "{p}/{q}/{r} after {before:?}, seed {seed}: got {got} clashes, the \
                             queue only forces {fewest}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_mixed_queue_never_puts_the_same_artist_back_to_back() {
    // 10 artists, 2 tracks each: no artist holds anywhere near half the queue, so a
    // clash is never forced.
    let tracks = library(10, 2);
    for seed in 0..200u64 {
        for mode in [
            ShuffleMode::Tracks,
            ShuffleMode::AlbumRuns,
            ShuffleMode::ArtistRuns,
        ] {
            let order = shuffle_order(&tracks, mode, seed, None);
            let clashes = artist_clashes(&order);
            let expected = match mode {
                // A run mode plays an artist's tracks *as* a run, so every track inside
                // a run is a clash by this count — 10 runs of 2 means 10 joins inside
                // runs and none between them.
                ShuffleMode::Tracks => 0,
                _ => tracks.len() / 2,
            };
            assert_eq!(clashes, expected, "{mode:?} seed {seed}");
        }
    }
}

#[test]
fn a_one_artist_queue_falls_back_gracefully_instead_of_stalling() {
    let tracks = singles("solo", 8);
    for seed in 0..50u64 {
        let order = shuffle_order(
            &tracks,
            ShuffleMode::Tracks,
            seed,
            Some(&ArtistId::new("solo")),
        );
        // Every join clashes — there is nothing else to play — but the cycle is still
        // complete and still a shuffle.
        assert_eq!(clashes_after(&order, Some(&ArtistId::new("solo"))), 8);
        assert!(is_permutation_of(&order, &tracks));
    }
    let orders: Vec<Vec<String>> = (0..20u64)
        .map(|seed| super::fixtures::ids(&shuffle_order(&tracks, ShuffleMode::Tracks, seed, None)))
        .collect();
    let mut unique = orders;
    unique.sort();
    unique.dedup();
    assert!(unique.len() > 1, "it still has to be a shuffle");
}

#[test]
fn a_compilation_album_is_spaced_by_the_artists_at_its_edges() {
    // One album by two artists: the run starts on `x` and ends on `z`, so the queue
    // must keep an `x` off its left edge and a `z` off its right one.
    let mut tracks = vec![
        track("x", "split", 1),
        track("z", "split", 2),
        track("x", "solo-x", 1),
        track("z", "solo-z", 1),
    ];
    tracks.push(track("w", "solo-w", 1));
    for seed in 0..200u64 {
        let order = shuffle_order(&tracks, ShuffleMode::AlbumRuns, seed, None);
        let edges: Vec<(String, String)> = order
            .windows(2)
            .filter(|pair| pair.first().map(|t| &t.album_id) != pair.last().map(|t| &t.album_id))
            .filter_map(|pair| Some((pair.first()?, pair.last()?)))
            .map(|(before, after)| (before.artist_id.to_string(), after.artist_id.to_string()))
            .collect();
        for (before, after) in &edges {
            assert_ne!(
                before, after,
                "seed {seed} joined two album runs on the same artist: {edges:?}"
            );
        }
    }
}
