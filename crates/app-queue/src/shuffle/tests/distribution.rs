//! The spread shuffle's distribution (phase 19, decision D14 in
//! `docs/plans/2026-11-29-decisions-log.md`): bounds measured and written up in
//! `docs/shuffle.md`, re-checked here so a regression shows up as a test failure
//! rather than a changed number nobody notices.

use app_core::ShuffleMode;

use super::fixtures::{artist_clashes, is_permutation_of, queue, singles};
use super::libraries::{two_heavy_library, zipf_library};
use super::metric_helpers::{longest_alternating_run, share, top3_artists};
use crate::shuffle::shuffle_order;

/// Enough seeds to see the distribution rather than one lucky draw, cheap enough for
/// `cargo test` on a 1,100-track library.
const SEEDS: std::ops::Range<u64> = 0..30;

#[test]
fn the_zipf_library_rarely_runs_two_artists_together() {
    let tracks = zipf_library();
    let top3 = top3_artists(&tracks);
    let overall_share = share(&tracks, &top3);
    let mut longest_runs = Vec::new();
    for seed in SEEDS {
        let order = shuffle_order(&tracks, ShuffleMode::Tracks, seed, None);
        assert_eq!(
            artist_clashes(&order),
            0,
            "seed {seed} left two tracks by the same artist adjacent, which this library \
             never has to accept"
        );
        longest_runs.push(longest_alternating_run(&order));
        let first_hundred = &order[..order.len().min(100)];
        let opening_share = share(first_hundred, &top3);
        assert!(
            (opening_share - overall_share).abs() <= 0.08,
            "seed {seed}: the top 3 artists held {opening_share:.3} of the first 100 tracks, \
             more than 8 points from their {overall_share:.3} overall share"
        );
    }
    let mean = longest_runs.iter().sum::<usize>() as f64 / longest_runs.len() as f64;
    let max = *longest_runs.iter().max().unwrap_or(&0);
    assert!(
        mean <= 8.0,
        "mean longest two-artist run was {mean}, not <= 8"
    );
    assert!(
        max <= 12,
        "longest two-artist run hit {max} on some seed, not <= 12"
    );
}

#[test]
fn the_two_heavy_library_stays_within_its_forced_alternation() {
    // 73% of the library is two artists, so some alternation cannot be avoided (see
    // decision D14) — this bounds how much, rather than asking for none.
    let tracks = two_heavy_library();
    let mut neighbour_counts = Vec::new();
    for seed in SEEDS {
        let order = shuffle_order(&tracks, ShuffleMode::Tracks, seed, None);
        neighbour_counts.push(artist_clashes(&order));
        let longest = longest_alternating_run(&order);
        assert!(
            longest <= 40,
            "seed {seed}: longest two-artist run was {longest}, not <= 40"
        );
    }
    let mean = neighbour_counts.iter().sum::<usize>() as f64 / neighbour_counts.len() as f64;
    assert!(
        mean <= 2.0,
        "mean same-artist neighbours was {mean}, not <= 2"
    );
}

#[test]
fn two_artists_with_three_tracks_each_are_forced_to_alternate() {
    let mut tracks = singles("x", 3);
    tracks.extend(singles("y", 3));
    for seed in 0..40u64 {
        let order = shuffle_order(&tracks, ShuffleMode::Tracks, seed, None);
        assert_eq!(
            artist_clashes(&order),
            0,
            "seed {seed}: two artists with three tracks each have to alternate perfectly"
        );
        assert!(is_permutation_of(&order, &tracks));
    }
}

/// Unlike artist boundaries (which [`crate::shuffle::repair`] cleans up after the
/// spread), nothing repairs an album boundary within one artist's own run — step 2 of
/// the algorithm is the spread alone, same as the thesis's. Measured over seeds 0..100
/// on this exact fixture: mean 0.4 same-album neighbours per cycle (11 boundaries),
/// never more than 2; this is a tendency, not the hard guarantee the artist-level
/// invariant gets, so the bound below is statistical rather than zero — see the known
/// limit in decision D14.
#[test]
fn albums_of_one_artist_are_mostly_spread_through_its_own_run() {
    // Four albums, three tracks each, one artist: nothing else to interleave with, so a
    // same-album pair here can only be the within-artist spread's own doing.
    let mut spec = Vec::new();
    for album in ["one", "two", "three", "four"] {
        for number in 1..=3u32 {
            spec.push(("solo", album, number));
        }
    }
    let tracks = queue(&spec);
    let mut total = 0usize;
    let mut max_in_one_cycle = 0usize;
    for seed in 0..100u64 {
        let order = shuffle_order(&tracks, ShuffleMode::Tracks, seed, None);
        let albums: Vec<&str> = order.iter().map(|t| t.album_title.as_str()).collect();
        let clashes = albums.windows(2).filter(|pair| pair[0] == pair[1]).count();
        total += clashes;
        max_in_one_cycle = max_in_one_cycle.max(clashes);
    }
    let mean = total as f64 / 100.0;
    assert!(
        mean <= 1.0,
        "mean same-album neighbours was {mean}, not <= 1.0"
    );
    assert!(
        max_in_one_cycle <= 4,
        "one cycle had {max_in_one_cycle} same-album neighbours, not <= 4"
    );
}
