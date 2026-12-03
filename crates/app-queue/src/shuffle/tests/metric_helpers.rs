//! Shared measurements for the distribution tests and the fy/spread metric report —
//! kept separate from `fixtures` because these look at a whole order's *shape* rather
//! than building one.

use std::collections::{HashMap, HashSet};

use app_core::{ArtistId, Track};

/// The longest run during which the artist sequence alternates strictly between two
/// artists (`A B A B ...`) — the owner's original complaint, reset by a same-artist
/// repeat and by a third artist showing up.
pub(super) fn longest_alternating_run(tracks: &[Track]) -> usize {
    let seq: Vec<&ArtistId> = tracks.iter().map(|t| &t.artist_id).collect();
    if seq.is_empty() {
        return 0;
    }
    let mut best = 1usize;
    let mut run = 1usize;
    for i in 1..seq.len() {
        let repeats_previous = seq[i] == seq[i - 1];
        let continues_alternation = i >= 2 && seq[i] == seq[i - 2] && !repeats_previous;
        run = if repeats_previous {
            1
        } else if i == 1 || continues_alternation {
            run + 1
        } else {
            2
        };
        best = best.max(run);
    }
    best
}

/// The three artists with the most tracks in `tracks`.
pub(super) fn top3_artists(tracks: &[Track]) -> HashSet<ArtistId> {
    let mut counts: HashMap<ArtistId, usize> = HashMap::new();
    for track in tracks {
        *counts.entry(track.artist_id.clone()).or_default() += 1;
    }
    let mut by_count: Vec<(ArtistId, usize)> = counts.into_iter().collect();
    by_count.sort_by_key(|&(_, count)| std::cmp::Reverse(count));
    by_count
        .into_iter()
        .take(3)
        .map(|(artist, _)| artist)
        .collect()
}

/// What share of `tracks` belongs to one of `artists`.
pub(super) fn share(tracks: &[Track], artists: &HashSet<ArtistId>) -> f64 {
    if tracks.is_empty() {
        return 0.0;
    }
    tracks
        .iter()
        .filter(|t| artists.contains(&t.artist_id))
        .count() as f64
        / tracks.len() as f64
}
