use std::collections::HashMap;

use app_core::{ArtistId, ShuffleMode, Track, TrackId};

use super::rng::Rng;
use super::unit::{Unit, units};

/// Orders `tracks` for playback in `mode`, reproducibly for a given `seed`.
///
/// Three things hold for every mode:
///
/// - **Coverage.** The result is a permutation of `tracks`: every track plays exactly
///   once, so nothing comes round again until the cycle is over.
/// - **Spacing.** The same artist is never left on both sides of a boundary as long as
///   the queue allows it — with one artist holding more than half of the queue it has to
///   happen, and then it happens as rarely as the queue forces it to.
/// - **Determinism.** Same `tracks`, same `mode`, same `seed`, same order.
///
/// `after` is the artist of the track that plays immediately *before* this order — the
/// track still playing when the rest of a cycle is reshuffled, or the last track of the
/// cycle that just ended — so the spacing rule also holds across that join. `None` when
/// nothing precedes the order.
///
/// `ShuffleMode::Off` returns the tracks as they came in: the queue restores the order it
/// was loaded in instead of asking for one, and this is the honest answer for a mode that
/// shuffles nothing.
pub fn shuffle_order(
    tracks: &[Track],
    mode: ShuffleMode,
    seed: u64,
    after: Option<&ArtistId>,
) -> Vec<Track> {
    if mode == ShuffleMode::Off {
        return tracks.to_vec();
    }
    schedule(units(tracks, mode), seed, after.cloned())
}

/// As [`shuffle_order`], but the track `current` points at stays first: the order a
/// queue gets when shuffle is turned on while something is playing, which must not
/// restart that track.
///
/// In the run modes the rest of `current`'s own run comes with it (see
/// [`Unit::rotate_to`]), so switching to "keep album runs" mid-album finishes that album
/// before moving on. A `current` that is not in `tracks` is ignored.
pub fn shuffle_order_from(
    tracks: &[Track],
    mode: ShuffleMode,
    seed: u64,
    current: &TrackId,
) -> Vec<Track> {
    if mode == ShuffleMode::Off {
        return tracks.to_vec();
    }
    let mut units = units(tracks, mode);
    let Some(at) = units.iter().position(|unit| unit.contains(current)) else {
        return shuffle_order(tracks, mode, seed, None);
    };
    let mut first = units.remove(at);
    first.rotate_to(current);
    let after = first.last_artist.clone();
    let mut order = first.tracks;
    order.extend(schedule(units, seed, Some(after)));
    order
}

/// Lays the units out one after another, each time taking one that does not start on the
/// artist the previous one ended on.
fn schedule(mut units: Vec<Unit>, seed: u64, after: Option<ArtistId>) -> Vec<Track> {
    let mut rng = Rng::new(seed);
    let mut waiting = Counts::of(&units);
    let mut order = Vec::new();
    let mut previous = after;
    while !units.is_empty() {
        let at = pick(&units, &waiting, previous.as_ref(), &mut rng);
        let Some(unit) = (at < units.len()).then(|| units.remove(at)) else {
            break;
        };
        waiting.take(&unit.first_artist);
        previous = Some(unit.last_artist.clone());
        order.extend(unit.tracks);
    }
    order
}

/// How many units still to place start on each artist. Kept alongside the units rather
/// than recounted for every candidate, which would make a long queue quadratic in the
/// count alone.
struct Counts(HashMap<ArtistId, usize>);

impl Counts {
    fn of(units: &[Unit]) -> Self {
        let mut counts: HashMap<ArtistId, usize> = HashMap::new();
        for unit in units {
            *counts.entry(unit.first_artist.clone()).or_default() += 1;
        }
        Self(counts)
    }

    fn get(&self, artist: &ArtistId) -> usize {
        self.0.get(artist).copied().unwrap_or(0)
    }

    fn take(&mut self, artist: &ArtistId) {
        if let Some(count) = self.0.get_mut(artist) {
            *count = count.saturating_sub(1);
        }
    }
}

/// Which of the units still waiting goes next: among those that do not start on
/// `previous`, the artist with the most units left to place, and a random one of those
/// when several are tied.
///
/// Preferring the artist who still has the most to come is what makes the spacing rule
/// hold whenever it can hold at all — it is the classic greedy for laying out a multiset
/// with no two equal neighbours — and the tie-break is where the shuffle's randomness
/// lives: with every artist holding one unit, every artist is tied and the pick is
/// uniform.
///
/// When *every* remaining unit starts on `previous` there is no legal pick left; one
/// then goes next anyway (chosen at random), which is the graceful fallback a queue made
/// of one artist needs instead of a stall.
fn pick(units: &[Unit], waiting: &Counts, previous: Option<&ArtistId>, rng: &mut Rng) -> usize {
    let legal: Vec<usize> = units
        .iter()
        .enumerate()
        .filter(|(_, unit)| Some(&unit.first_artist) != previous)
        .map(|(at, _)| at)
        .collect();
    if legal.is_empty() {
        return rng.below(units.len());
    }
    let allowed: Vec<(usize, usize)> = without_dead_ends(units, legal)
        .into_iter()
        .filter_map(|at| {
            units
                .get(at)
                .map(|unit| (at, waiting.get(&unit.first_artist)))
        })
        .collect();
    if allowed.is_empty() {
        return rng.below(units.len());
    }
    let best = allowed.iter().map(|(_, count)| *count).max().unwrap_or(0);
    let tied: Vec<usize> = allowed
        .into_iter()
        .filter(|(_, count)| *count == best)
        .map(|(at, _)| at)
        .collect();
    tied.get(rng.below(tied.len())).copied().unwrap_or(0)
}

/// Drops the candidates that would strand the queue: a unit whose *last* artist is the
/// only artist left to follow it (a compilation album run ending on the one artist whose
/// tracks are all that remain). Counting only the artist a unit *starts* on cannot see
/// that one step ahead, and a stranded pick is a clash the queue did not have to have.
/// Dropping them all would strand the queue just as surely, so then nothing is dropped.
fn without_dead_ends(units: &[Unit], legal: Vec<usize>) -> Vec<usize> {
    if units.len() < 2 {
        return legal;
    }
    let safe: Vec<usize> = legal
        .iter()
        .copied()
        .filter(|at| {
            units.get(*at).is_some_and(|unit| {
                units
                    .iter()
                    .enumerate()
                    .any(|(other, rest)| other != *at && rest.first_artist != unit.last_artist)
            })
        })
        .collect();
    if safe.is_empty() { legal } else { safe }
}
