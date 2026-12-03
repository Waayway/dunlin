use app_core::{ArtistId, ShuffleMode, Track, TrackId};

use super::repair::repair;
use super::rng::Rng;
use super::spread::{SPREAD_JITTER, spread_units};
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

/// Spreads the units across the cycle (see `docs/shuffle.md`), then repairs the
/// boundaries the spread left clashing where the queue still allows it.
fn schedule(units: Vec<Unit>, seed: u64, after: Option<ArtistId>) -> Vec<Track> {
    let mut rng = Rng::new(seed);
    let spread = spread_units(units, SPREAD_JITTER, &mut rng);
    repair(spread, after.as_ref())
        .into_iter()
        .flat_map(|unit| unit.tracks)
        .collect()
}
