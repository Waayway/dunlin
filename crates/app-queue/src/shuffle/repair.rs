use app_core::ArtistId;

use super::unit::Unit;

/// How far the repair pass looks for a unit to swap with when the one about to play
/// clashes with the one before it. Bounds the search, so the whole pass stays
/// `O(n * REPAIR_WINDOW)` rather than quadratic in a long queue.
const REPAIR_WINDOW: usize = 40;

/// Fixes the boundaries the spread left clashing: a unit whose first artist is the
/// artist that just played. Keeps today's invariant (no two units touch across a
/// boundary on the same artist, as rarely as the queue allows) without the greedy
/// bookkeeping the old scheduler needed for it — the spread has already done almost
/// all of the work, so this pass only has to clean up what is left.
///
/// Scans left to right; for each clash it finds, [`find_swap`] looks within
/// [`REPAIR_WINDOW`] units for a swap that fixes it, nearest first. No candidate in the
/// window — or no other artist left at all, as with one artist holding the whole queue
/// — leaves the clash as the queue's own doing, and the pass moves on rather than
/// looping over it.
pub(super) fn repair(mut units: Vec<Unit>, after: Option<&ArtistId>) -> Vec<Unit> {
    for at in 0..units.len() {
        if clashes(&units, at, after)
            && let Some((x, y)) = find_swap(&units, at, after)
        {
            units.swap(x, y);
        }
    }
    units
}

/// Whether the unit at `at` starts on the artist that played immediately before it:
/// `after` for the queue's first unit, the previous unit's last artist otherwise.
fn clashes(units: &[Unit], at: usize, after: Option<&ArtistId>) -> bool {
    let previous = match at.checked_sub(1) {
        Some(before) => Some(&units[before].last_artist),
        None => after,
    };
    previous == Some(&units[at].first_artist)
}

/// A swap that fixes the clash at `at`: either the unit at `at` can change (so it no
/// longer starts on `previous`), or the unit right before it can (so it no longer ends
/// on what `at` starts on) — a clash between a lone spacer and two of the same artist
/// can only be fixed from the earlier side, which is why both are tried. Candidates
/// come from within [`REPAIR_WINDOW`] of whichever of the two is being swapped, nearest
/// to `at` first (see [`worth_swapping`] for what makes one safe).
fn find_swap(units: &[Unit], at: usize, after: Option<&ArtistId>) -> Option<(usize, usize)> {
    let len = units.len();
    let anchors: &[usize] = if at == 0 { &[at] } else { &[at, at - 1] };
    (1..=REPAIR_WINDOW).find_map(|distance| {
        for &anchor in anchors {
            if let Some(candidate) = anchor.checked_add(distance).filter(|c| *c < len)
                && worth_swapping(units, at, anchor, candidate, after)
            {
                return Some((anchor, candidate));
            }
            if let Some(candidate) = anchor.checked_sub(distance)
                && worth_swapping(units, at, anchor, candidate, after)
            {
                return Some((anchor, candidate));
            }
        }
        None
    })
}

/// Whether swapping the units at `x` and `y` is worth doing to fix the clash at `at`.
/// It must actually resolve the `(at - 1, at)` boundary — non-negotiable. Beyond that,
/// a touched boundary that ends at or after `at` has not been scanned yet, so a new
/// clash there still gets its own turn later in this pass; it is enough that, across
/// those, the swap does not raise the total. A touched boundary that ends before `at`
/// has already been scanned and finalised and will not be looked at again, so the swap
/// must not introduce a new clash there at all.
fn worth_swapping(units: &[Unit], at: usize, x: usize, y: usize, after: Option<&ArtistId>) -> bool {
    let target = (at.checked_sub(1), at);
    let was_clashing = boundary_clashes(units, target.0, target.1, after, None);
    let swapped = Some((x, y));
    if !was_clashing || boundary_clashes(units, target.0, target.1, after, swapped) {
        return false;
    }
    let (finalised, pending): (Vec<_>, Vec<_>) = touched_boundaries(units.len(), x, y)
        .into_iter()
        .partition(|&(_, right)| right < at);
    let finalised_stays_clean = finalised
        .iter()
        .all(|&(left, right)| !boundary_clashes(units, left, right, after, swapped));
    let count = |set: &[(Option<usize>, usize)], swapped| {
        set.iter()
            .filter(|&&(left, right)| boundary_clashes(units, left, right, after, swapped))
            .count()
    };
    finalised_stays_clean && count(&pending, swapped) <= count(&pending, None)
}

/// The distinct boundaries either `x` or `y` sits next to: up to four pairs
/// `(left, right)`, `left` being `None` at the very front of the queue (where the
/// comparison is against `after` instead of another unit).
fn touched_boundaries(len: usize, x: usize, y: usize) -> Vec<(Option<usize>, usize)> {
    let mut boundaries = vec![(x.checked_sub(1), x), (y.checked_sub(1), y)];
    if x + 1 < len {
        boundaries.push((Some(x), x + 1));
    }
    if y + 1 < len {
        boundaries.push((Some(y), y + 1));
    }
    boundaries.sort_unstable();
    boundaries.dedup();
    boundaries
}

/// Whether `left`'s last artist equals `right`'s first artist — `after` standing in for
/// `left` when `left` is `None` (the queue's very first unit). `swapped`, when given, as
/// `(x, y)`, reads positions `x` and `y` as if they had already traded places.
fn boundary_clashes(
    units: &[Unit],
    left: Option<usize>,
    right: usize,
    after: Option<&ArtistId>,
    swapped: Option<(usize, usize)>,
) -> bool {
    let unit_at = |index: usize| match swapped {
        Some((x, y)) if index == x => &units[y],
        Some((x, y)) if index == y => &units[x],
        _ => &units[index],
    };
    match left {
        Some(left) => unit_at(left).last_artist == unit_at(right).first_artist,
        None => after == Some(&unit_at(right).first_artist),
    }
}
