use std::collections::{HashMap, HashSet};

use app_core::{AlbumId, ArtistId, Track, TrackId, base_title};

use crate::weight::recency_weights;

/// The narrowest era the seed will claim, in years. A queue of one album would otherwise
/// have a spread of zero and turn the era term into a cliff: in or out, nothing between.
const MIN_ERA_SPREAD: f32 = 3.0;

/// What a queue says about what should play next: which artists and albums it leans on
/// and which era it sits in, each weighted towards the tracks played most recently
/// (`weight::recency_weights`), plus the tracks it already holds so the station cannot
/// hand any of them back.
///
/// Genres are deliberately absent: TIDAL's catalogue JSON carries a `genres` array per
/// track, but the `tidlers` `Track` model drops it (the same gap `mapping::track`
/// documents for `ai`), so nothing in `app_core::Track` can carry one yet. Artist and
/// album affinity stand in for it — two tracks by the same or an adjacent artist are in
/// practice the genre signal we have — and the era comes from `TrackMeta::release_year`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RadioSeed {
    /// Weight per artist, scaled so the strongest artist in the queue is 1.0.
    artists: HashMap<ArtistId, f32>,
    /// The same for albums, which is what keeps a station started from one album closer
    /// to that album than to the artist's whole output.
    albums: HashMap<AlbumId, f32>,
    /// The weighted mean release year, and the weighted mean distance from it. `None`
    /// when no track in the queue carried a year.
    era: Option<f32>,
    era_spread: f32,
    /// Every track id the queue holds, and every (base title, artist) pair, so neither
    /// the same track nor another edition of it can be served back.
    known: HashSet<TrackId>,
    known_editions: HashSet<(String, String)>,
    /// The queue's distinct tracks, most recently played first: what TIDAL is asked for
    /// radio/mix candidates.
    recent: Vec<TrackId>,
}

impl RadioSeed {
    /// Builds the seed from a queue **in play order** — oldest first, the track playing
    /// now (or the last one played) last, which is the end the weighting leans on.
    pub fn from_queue(tracks: &[Track]) -> Self {
        let weights = recency_weights(tracks.len());
        let mut artists: HashMap<ArtistId, f32> = HashMap::new();
        let mut albums: HashMap<AlbumId, f32> = HashMap::new();
        let mut known = HashSet::new();
        let mut known_editions = HashSet::new();
        let mut years: Vec<(f32, f32)> = Vec::new();

        for (track, weight) in tracks.iter().zip(weights) {
            *artists.entry(track.artist_id.clone()).or_default() += weight;
            if !track.album_id.as_str().is_empty() {
                *albums.entry(track.album_id.clone()).or_default() += weight;
            }
            known.insert(track.id.clone());
            known_editions.insert(edition_key(track));
            if let Some(year) = track.meta.release_year {
                years.push((year as f32, weight));
            }
        }

        let (era, era_spread) = era_of(&years);
        let mut recent: Vec<TrackId> = Vec::new();
        for track in tracks.iter().rev() {
            if !recent.contains(&track.id) {
                recent.push(track.id.clone());
            }
        }

        Self {
            artists: scaled(artists),
            albums: scaled(albums),
            era,
            era_spread,
            known,
            known_editions,
            recent,
        }
    }

    /// True when there is nothing to seed from, so a caller can skip the whole fetch.
    pub fn is_empty(&self) -> bool {
        self.recent.is_empty()
    }

    /// How strongly the queue leans on this artist, `0.0..=1.0`.
    pub fn artist_weight(&self, artist: &ArtistId) -> f32 {
        self.artists.get(artist).copied().unwrap_or(0.0)
    }

    pub fn album_weight(&self, album: &AlbumId) -> f32 {
        self.albums.get(album).copied().unwrap_or(0.0)
    }

    /// The era the queue sits in: the weighted mean release year and the weighted spread
    /// around it (at least [`MIN_ERA_SPREAD`] years). `None` when no track carried a year.
    pub fn era(&self) -> Option<(f32, f32)> {
        self.era.map(|year| (year, self.era_spread))
    }

    /// True when the queue already holds this track — the same id, or another edition of
    /// the same recording by the same artist.
    pub fn knows(&self, track: &Track) -> bool {
        self.known.contains(&track.id) || self.known_editions.contains(&edition_key(track))
    }

    /// The tracks to ask TIDAL for candidates: the queue's own, most recently played
    /// first, at most `limit` of them.
    pub fn seed_tracks(&self, limit: usize) -> Vec<TrackId> {
        self.recent.iter().take(limit).cloned().collect()
    }
}

/// `(base title, artist id)` — the same key `app_core::prefer_clean_tracks` compares
/// editions by, so "Sea Fog" and "Sea Fog (Explicit)" by one artist are one recording
/// here too.
fn edition_key(track: &Track) -> (String, String) {
    (
        base_title(&track.title),
        track.artist_id.as_str().to_string(),
    )
}

/// Scales a weight map so its largest entry is 1.0, which keeps a score from a 400-track
/// queue comparable with one from a 5-track queue.
fn scaled<K: std::hash::Hash + Eq>(weights: HashMap<K, f32>) -> HashMap<K, f32> {
    let max = weights.values().copied().fold(0.0_f32, f32::max);
    if max <= 0.0 {
        return weights;
    }
    weights
        .into_iter()
        .map(|(key, weight)| (key, weight / max))
        .collect()
}

/// The weighted mean year and the weighted mean absolute deviation from it.
fn era_of(years: &[(f32, f32)]) -> (Option<f32>, f32) {
    let total: f32 = years.iter().map(|(_, weight)| *weight).sum();
    if total <= 0.0 {
        return (None, MIN_ERA_SPREAD);
    }
    let mean: f32 = years
        .iter()
        .map(|(year, weight)| year * weight)
        .sum::<f32>()
        / total;
    let spread: f32 = years
        .iter()
        .map(|(year, weight)| (year - mean).abs() * weight)
        .sum::<f32>()
        / total;
    (Some(mean), spread.max(MIN_ERA_SPREAD))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{queue, track};

    #[test]
    fn an_empty_queue_seeds_nothing() {
        let seed = RadioSeed::from_queue(&[]);
        assert!(seed.is_empty());
        assert_eq!(seed.era(), None);
        assert!(seed.seed_tracks(5).is_empty());
    }

    #[test]
    fn the_recent_end_of_the_queue_weighs_most() {
        // Two tracks by "old" then two by "new": the same count either side, so the
        // only thing between them is where in the queue they sit.
        let seed = RadioSeed::from_queue(&queue(&[("a-old", 2), ("a-new", 2)]));
        let new = seed.artist_weight(&ArtistId::new("a-new"));
        let old = seed.artist_weight(&ArtistId::new("a-old"));
        assert!(new > old, "new {new} vs old {old}");
        assert_eq!(new, 1.0, "the strongest artist is scaled to 1.0");
    }

    #[test]
    fn an_artist_the_queue_never_had_weighs_nothing() {
        let seed = RadioSeed::from_queue(&queue(&[("a1", 3)]));
        assert_eq!(seed.artist_weight(&ArtistId::new("nobody")), 0.0);
        assert_eq!(seed.album_weight(&AlbumId::new("nothing")), 0.0);
    }

    #[test]
    fn the_era_is_the_weighted_mean_of_the_years_it_has() {
        let seed = RadioSeed::from_queue(&[track("t1", "a1", 1990), track("t2", "a1", 2020)]);
        let (year, spread) = seed.era().expect("both tracks carry a year");
        assert!(
            year > 2005.0,
            "the recent end pulls the mean past the midpoint: {year}"
        );
        assert!(spread >= MIN_ERA_SPREAD);
    }

    #[test]
    fn a_queue_with_no_years_has_no_era() {
        let mut bare = track("t1", "a1", 2000);
        bare.meta.release_year = None;
        assert_eq!(RadioSeed::from_queue(&[bare]).era(), None);
    }

    #[test]
    fn every_queue_track_and_every_edition_of_it_is_known() {
        let tracks = queue(&[("a1", 2)]);
        let seed = RadioSeed::from_queue(&tracks);
        assert!(seed.knows(&tracks[0]));
        let mut other_edition = tracks[0].clone();
        other_edition.id = TrackId::new("someone-elses-id");
        other_edition.title = format!("{} (Explicit)", tracks[0].title);
        other_edition.explicit = true;
        assert!(
            seed.knows(&other_edition),
            "another edition of a queued recording is already known"
        );
    }

    #[test]
    fn seed_tracks_are_the_most_recent_distinct_ones() {
        let mut tracks = queue(&[("a1", 3)]);
        tracks.push(tracks[2].clone());
        let seed = RadioSeed::from_queue(&tracks);
        let ids: Vec<String> = seed
            .seed_tracks(2)
            .iter()
            .map(|id| id.as_str().to_string())
            .collect();
        assert_eq!(ids, vec!["a1-3", "a1-2"], "newest first, no repeats");
    }
}
