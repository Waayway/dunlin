use std::collections::{HashMap, HashSet};

use app_core::{ArtistId, CatalogFilter, Track, base_title};

use crate::score::score;
use crate::seed::RadioSeed;

/// How long a station is and how much of one artist it may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StationLimits {
    /// How many tracks to hand back at most.
    pub tracks: usize,
    /// How many tracks by one artist a station may hold. A hard cap, not a preference:
    /// a station built from candidates with too few artists comes back **short** rather
    /// than repetitive — variety is the whole point of a radio, and a short station is
    /// honest about how little TIDAL offered.
    pub per_artist: usize,
}

impl Default for StationLimits {
    fn default() -> Self {
        Self {
            tracks: 50,
            per_artist: 2,
        }
    }
}

/// Ranks `candidates` against `seed` and lays them out as a station.
///
/// In order: the user's [`CatalogFilter`] is applied to the candidates (blocked artists
/// and tracks out, the clean edition preferred, AI-generated tracks dropped unless the
/// setting allows them — `CatalogFilter::playable`), anything the queue already holds is
/// dropped, what is left is scored (`score`) and sorted best first, and the result is
/// laid out so the same artist is not left back to back while another artist is still
/// available.
///
/// Deterministic: no randomness anywhere, and every tie is broken by popularity and then
/// by track id, so the same seed and candidates always give the same station.
pub fn station(
    seed: &RadioSeed,
    candidates: Vec<Track>,
    filter: &CatalogFilter,
    limits: StationLimits,
) -> Vec<Track> {
    let mut ranked = rank(seed, fresh(seed, filter.playable(candidates)));
    lay_out(&mut ranked, limits)
}

/// Drops what the queue already holds and what the candidate list repeats: the same id
/// twice (two endpoints returning one track), or two editions of one recording.
fn fresh(seed: &RadioSeed, candidates: Vec<Track>) -> Vec<Track> {
    let mut seen_ids = HashSet::new();
    let mut seen_editions = HashSet::new();
    candidates
        .into_iter()
        .filter(|track| {
            !seed.knows(track)
                && seen_ids.insert(track.id.clone())
                && seen_editions.insert((
                    base_title(&track.title),
                    track.artist_id.as_str().to_string(),
                ))
        })
        .collect()
}

/// Best fit first. `f32::total_cmp` rather than `partial_cmp`: a NaN score cannot come
/// out of `score` today, but a sort that panics on one would be a poor way to find out.
fn rank(seed: &RadioSeed, candidates: Vec<Track>) -> Vec<Track> {
    let mut scored: Vec<(f32, Track)> = candidates
        .into_iter()
        .map(|track| (score(seed, &track), track))
        .collect();
    scored.sort_by(|(left_score, left), (right_score, right)| {
        right_score
            .total_cmp(left_score)
            .then_with(|| right.meta.popularity.cmp(&left.meta.popularity))
            .then_with(|| left.id.as_str().cmp(right.id.as_str()))
    });
    scored.into_iter().map(|(_, track)| track).collect()
}

/// Takes from the ranked list in order, skipping a track whose artist just played when
/// another artist is still available, and never passing `per_artist` tracks for one
/// artist.
fn lay_out(ranked: &mut Vec<Track>, limits: StationLimits) -> Vec<Track> {
    let mut picked: Vec<Track> = Vec::new();
    let mut counts: HashMap<ArtistId, usize> = HashMap::new();
    let mut previous: Option<ArtistId> = None;

    while picked.len() < limits.tracks {
        let under_cap =
            |track: &Track| counts.get(&track.artist_id).copied().unwrap_or(0) < limits.per_artist;
        let at = ranked
            .iter()
            .position(|track| under_cap(track) && Some(&track.artist_id) != previous.as_ref())
            .or_else(|| ranked.iter().position(under_cap));
        let Some(at) = at else { break };
        let track = ranked.remove(at);
        *counts.entry(track.artist_id.clone()).or_default() += 1;
        previous = Some(track.artist_id.clone());
        picked.push(track);
    }

    picked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{candidate, queue, track};
    use app_core::{BlockList, TrackId};

    fn seed_of(artists: &[(&str, usize)]) -> RadioSeed {
        RadioSeed::from_queue(&queue(artists))
    }

    #[test]
    fn nothing_the_queue_already_holds_comes_back() {
        let tracks = queue(&[("a1", 3)]);
        let seed = RadioSeed::from_queue(&tracks);
        let station = station(
            &seed,
            tracks.clone(),
            &CatalogFilter::default(),
            StationLimits::default(),
        );
        assert!(station.is_empty(), "every candidate was already queued");
    }

    #[test]
    fn a_candidate_served_twice_appears_once() {
        let seed = seed_of(&[("a1", 2)]);
        let twice = candidate("c1", "a-new", 2016);
        let station = station(
            &seed,
            vec![twice.clone(), twice.clone()],
            &CatalogFilter::default(),
            StationLimits::default(),
        );
        assert_eq!(station.len(), 1);
    }

    #[test]
    fn another_edition_of_the_same_candidate_appears_once() {
        let seed = seed_of(&[("a1", 2)]);
        let clean = candidate("c1", "a-new", 2016);
        let mut explicit = clean.clone();
        explicit.id = TrackId::new("c1-explicit");
        explicit.title = format!("{} (Explicit)", clean.title);
        explicit.explicit = true;
        let station = station(
            &seed,
            vec![clean, explicit],
            &CatalogFilter::default(),
            StationLimits::default(),
        );
        assert_eq!(station.len(), 1);
    }

    #[test]
    fn blocked_artists_and_tracks_never_reach_a_station() {
        let seed = seed_of(&[("a1", 2)]);
        let filter = CatalogFilter {
            blocked: BlockList::new([ArtistId::new("a-blocked")], [TrackId::new("c2")]),
            ..CatalogFilter::default()
        };
        let station = station(
            &seed,
            vec![
                candidate("c1", "a-blocked", 2016),
                candidate("c2", "a-fine", 2016),
                candidate("c3", "a-fine", 2016),
            ],
            &filter,
            StationLimits::default(),
        );
        let ids: Vec<&str> = station.iter().map(|track| track.id.as_str()).collect();
        assert_eq!(ids, vec!["c3"]);
    }

    #[test]
    fn ai_candidates_are_dropped_unless_the_setting_allows_them() {
        let seed = seed_of(&[("a1", 2)]);
        let mut ai = candidate("c-ai", "a-new", 2016);
        ai.ai = true;
        let human = candidate("c-human", "a-other", 2016);
        let candidates = vec![ai, human];

        // What `Settings::default()` builds: the AI filter on, AI tracks unplayable.
        let ai_off = CatalogFilter {
            allow_ai: false,
            ..CatalogFilter::default()
        };
        let filtered = station(&seed, candidates.clone(), &ai_off, StationLimits::default());
        let ids: Vec<&str> = filtered.iter().map(|track| track.id.as_str()).collect();
        assert_eq!(ids, vec!["c-human"], "the AI track never reaches a station");

        let both = station(
            &seed,
            candidates,
            &CatalogFilter::default(),
            StationLimits::default(),
        );
        assert_eq!(both.len(), 2, "with AI allowed, both are candidates");
    }

    #[test]
    fn the_artists_the_queue_leans_on_come_first() {
        let seed = seed_of(&[("a-loved", 6)]);
        let station = station(
            &seed,
            vec![
                candidate("c-stranger", "a-stranger", 2016),
                candidate("c-loved", "a-loved", 2016),
            ],
            &CatalogFilter::default(),
            StationLimits::default(),
        );
        assert_eq!(station[0].id.as_str(), "c-loved");
    }

    #[test]
    fn the_same_artist_is_not_left_back_to_back() {
        let seed = seed_of(&[("a-loved", 6)]);
        let station = station(
            &seed,
            vec![
                candidate("c1", "a-loved", 2016),
                candidate("c2", "a-loved", 2016),
                candidate("c3", "a-other", 2016),
            ],
            &CatalogFilter::default(),
            StationLimits::default(),
        );
        let artists: Vec<&str> = station
            .iter()
            .map(|track| track.artist_id.as_str())
            .collect();
        assert_eq!(artists, vec!["a-loved", "a-other", "a-loved"]);
    }

    #[test]
    fn one_artist_never_passes_the_cap() {
        let seed = seed_of(&[("a-loved", 6)]);
        let candidates: Vec<Track> = (1..=8)
            .map(|at| candidate(&format!("c{at}"), "a-loved", 2016))
            .collect();
        let station = station(
            &seed,
            candidates,
            &CatalogFilter::default(),
            StationLimits::default(),
        );
        assert_eq!(
            station.len(),
            StationLimits::default().per_artist,
            "short rather than repetitive"
        );
    }

    #[test]
    fn a_station_is_never_longer_than_asked_for() {
        let seed = seed_of(&[("a1", 2)]);
        let candidates: Vec<Track> = (1..=20)
            .map(|at| candidate(&format!("c{at}"), &format!("a{at}"), 2016))
            .collect();
        let limits = StationLimits {
            tracks: 5,
            per_artist: 2,
        };
        assert_eq!(
            station(&seed, candidates, &CatalogFilter::default(), limits).len(),
            5
        );
    }

    #[test]
    fn the_same_seed_and_candidates_always_give_the_same_station() {
        let seed = seed_of(&[("a1", 4)]);
        let candidates: Vec<Track> = (1..=12)
            .map(|at| candidate(&format!("c{at}"), &format!("a{}", at % 4), 2010 + at as u16))
            .collect();
        let once = station(
            &seed,
            candidates.clone(),
            &CatalogFilter::default(),
            StationLimits::default(),
        );
        let twice = station(
            &seed,
            candidates,
            &CatalogFilter::default(),
            StationLimits::default(),
        );
        assert_eq!(once, twice);
        assert!(!once.is_empty());
    }

    #[test]
    fn no_candidates_is_an_empty_station_not_a_panic() {
        assert!(
            station(
                &seed_of(&[("a1", 2)]),
                Vec::new(),
                &CatalogFilter::default(),
                StationLimits::default()
            )
            .is_empty()
        );
        assert!(
            station(
                &RadioSeed::from_queue(&[]),
                vec![track("c1", "a1", 2016)],
                &CatalogFilter::default(),
                StationLimits::default()
            )
            .len()
                == 1,
            "an empty queue still ranks what TIDAL offered"
        );
    }
}
