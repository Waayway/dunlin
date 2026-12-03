//! Re-run with
//! `direnv exec . cargo test -p app-queue --lib metrics_report -- --ignored --nocapture`
//! to reprint the fy-vs-spread table behind decision D14
//! (`docs/plans/2026-11-29-decisions-log.md`) and `docs/shuffle.md`.

use std::collections::HashSet;

use app_core::{ArtistId, ShuffleMode, Track};

use super::fixtures::artist_clashes;
use super::libraries::{two_heavy_library, zipf_library};
use super::metric_helpers::{longest_alternating_run, share, top3_artists};
use crate::shuffle::rng::{Rng, shuffle};
use crate::shuffle::shuffle_order;

const SEEDS: u64 = 30;

/// Plain Fisher-Yates over the whole track list, oblivious to artist or album — the
/// yardstick decision D14 measures the spread against, not a mode this crate offers.
fn fy_order(tracks: &[Track], seed: u64) -> Vec<Track> {
    let mut rng = Rng::new(seed);
    let mut order = tracks.to_vec();
    shuffle(&mut order, &mut rng);
    order
}

fn print_row(
    library: &str,
    algorithm: &str,
    tracks: &[Track],
    top3: &HashSet<ArtistId>,
    overall_share: f64,
    order_fn: impl Fn(&[Track], u64) -> Vec<Track>,
) {
    let mut neighbours = Vec::new();
    let mut longest_runs = Vec::new();
    for seed in 0..SEEDS {
        let order = order_fn(tracks, seed);
        neighbours.push(artist_clashes(&order));
        longest_runs.push(longest_alternating_run(&order));
    }
    let mean = |values: &[usize]| values.iter().sum::<usize>() as f64 / values.len() as f64;
    let max = |values: &[usize]| *values.iter().max().unwrap_or(&0);
    let first_hundred_share = share(&order_fn(tracks, 0)[..tracks.len().min(100)], top3);
    println!(
        "{library:>9} {algorithm:>6}: neighbours mean={:>6.2} max={:>3}  longest_run mean={:>6.2} \
         max={:>3}  top-3 first 100={first_hundred_share:.3} (overall {overall_share:.3})",
        mean(&neighbours),
        max(&neighbours),
        mean(&longest_runs),
        max(&longest_runs),
    );
}

#[test]
#[ignore]
fn print_fy_vs_spread_metrics() {
    for (name, tracks) in [("zipf", zipf_library()), ("two-heavy", two_heavy_library())] {
        let top3 = top3_artists(&tracks);
        let overall_share = share(&tracks, &top3);
        print_row(name, "fy", &tracks, &top3, overall_share, fy_order);
        print_row(name, "spread", &tracks, &top3, overall_share, |t, seed| {
            shuffle_order(t, ShuffleMode::Tracks, seed, None)
        });
    }
}
