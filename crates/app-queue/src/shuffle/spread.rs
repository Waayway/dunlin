use std::collections::HashMap;
use std::hash::Hash;

use super::rng::{Rng, shuffle};
use super::unit::Unit;

/// How far apart the ends of an artist's group land, relative to the gap between two of
/// its units, chosen by simulation (`docs/shuffle.md`): wide enough that two big
/// artists' groups essentially never line up into a long alternating run, narrow enough
/// that one artist's own spacing does not read as a metronome.
pub(super) const SPREAD_JITTER: f64 = 0.5;

/// Groups the units by artist, gives every artist its own ordered run (its albums
/// shuffled and spread, see [`artist_sequence`]), then spreads those runs across the
/// whole cycle the same way a single artist's albums are spread across its own run.
pub(super) fn spread_units(units: Vec<Unit>, jitter: f64, rng: &mut Rng) -> Vec<Unit> {
    let sequences: Vec<Vec<Unit>> = group_by(units, |unit| unit.first_artist.clone())
        .into_iter()
        .map(|artist_units| artist_sequence(artist_units, jitter, rng))
        .collect();
    spread(sequences, jitter, rng)
}

/// One artist's own units, in the order they play within that artist's share of the
/// cycle: each album's units shuffled among themselves, then the albums spread along
/// the artist's run with the same technique the top level uses on artists, so an artist
/// with several albums does not simply play them back one after another.
fn artist_sequence(units: Vec<Unit>, jitter: f64, rng: &mut Rng) -> Vec<Unit> {
    let mut albums = group_by(units, |unit| unit.first_album.clone());
    for album in &mut albums {
        shuffle(album, rng);
    }
    spread(albums, jitter, rng)
}

/// Groups `items` by `key`, keeping the groups in the order their key first appears —
/// unlike a `HashMap`'s own iteration order, the same for the same input every time, so
/// the random draws [`spread`] makes per group land in a reproducible order.
fn group_by<T, K: Eq + Hash + Clone>(items: Vec<T>, key: impl Fn(&T) -> K) -> Vec<Vec<T>> {
    let mut order: Vec<K> = Vec::new();
    let mut groups: HashMap<K, Vec<T>> = HashMap::new();
    for item in items {
        let group_key = key(&item);
        if !groups.contains_key(&group_key) {
            order.push(group_key.clone());
        }
        groups.entry(group_key).or_default().push(item);
    }
    order
        .into_iter()
        .filter_map(|key| groups.remove(&key))
        .collect()
}

/// The Spotify/KTH "spread" (`docs/shuffle.md`): every group gets its own random offset
/// in `[0, 1)`, and each of its members a position along `(i + offset) / n`, nudged by
/// its own jitter in `+-jitter / n`. Flattening by sorting every member of every group
/// by that position interleaves the groups roughly evenly — a bigger group spans the
/// same `[0, 1)` range as a smaller one, just with more members along it — while each
/// group's own random offset keeps different groups from lining up on a fixed beat.
fn spread(groups: Vec<Vec<Unit>>, jitter: f64, rng: &mut Rng) -> Vec<Unit> {
    let mut slots: Vec<(f64, u64, Unit)> = Vec::new();
    for group in groups {
        let len = group.len();
        if len == 0 {
            continue;
        }
        let offset = rng.unit_interval();
        for (i, unit) in group.into_iter().enumerate() {
            let jitter_i = (rng.unit_interval() * 2.0 - 1.0) * jitter / len as f64;
            let position = (i as f64 + offset) / len as f64 + jitter_i;
            // `sort_by` needs a total order; two positions landing on the exact same
            // float is not something the jitter is expected to produce, but keeping
            // the tie-break seeded rather than incidental is what keeps the result
            // reproducible if it ever does.
            slots.push((position, rng.next(), unit));
        }
    }
    slots.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    slots.into_iter().map(|(_, _, unit)| unit).collect()
}
