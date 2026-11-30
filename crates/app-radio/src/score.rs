use app_core::Track;

use crate::seed::RadioSeed;

/// How much each signal is worth. Artist affinity leads because it is the strongest
/// genre signal `app_core::Track` can carry (see [`RadioSeed`]); the album term keeps a
/// station started from one album near that album; era is the "and from roughly these
/// years" part of the brief; popularity is only a nudge, so a station does not collapse
/// into TIDAL's charts.
const ARTIST_WEIGHT: f32 = 1.0;
const ALBUM_WEIGHT: f32 = 0.35;
const ERA_WEIGHT: f32 = 0.5;
const POPULARITY_WEIGHT: f32 = 0.15;

/// What a candidate with no release year scores on the era term: the middle, not zero.
/// A payload that did not carry a year says nothing about the track's era, and punishing
/// it would quietly rank whole endpoints (whose items come with no embedded album) last.
const UNKNOWN_ERA: f32 = 0.5;

/// How well one candidate fits the seed, higher is better. Pure arithmetic over the
/// seed's weights and the track's own fields: no randomness anywhere, so the same seed
/// and the same candidates always produce the same score.
pub fn score(seed: &RadioSeed, track: &Track) -> f32 {
    ARTIST_WEIGHT * seed.artist_weight(&track.artist_id)
        + ALBUM_WEIGHT * seed.album_weight(&track.album_id)
        + ERA_WEIGHT * era_fit(seed, track)
        + POPULARITY_WEIGHT * (track.meta.popularity.min(100) as f32 / 100.0)
}

/// 1.0 for a candidate released at the seed's mean year, falling off over the seed's own
/// spread — so a queue that sits in one year is strict and a queue spanning decades is
/// not. Never negative: a far-off candidate is simply no help, not a penalty.
fn era_fit(seed: &RadioSeed, track: &Track) -> f32 {
    let Some((mean, spread)) = seed.era() else {
        return UNKNOWN_ERA;
    };
    let Some(year) = track.meta.release_year else {
        return UNKNOWN_ERA;
    };
    let distance = (year as f32 - mean).abs() / spread;
    1.0 / (1.0 + distance * distance)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{queue, track};

    #[test]
    fn an_artist_the_queue_leans_on_outscores_a_stranger() {
        let seed = RadioSeed::from_queue(&queue(&[("a1", 4)]));
        let known = track("c1", "a1", 2015);
        let stranger = track("c2", "a-nobody", 2015);
        assert!(score(&seed, &known) > score(&seed, &stranger));
    }

    #[test]
    fn a_candidate_in_the_queues_era_outscores_one_decades_away() {
        let seed = RadioSeed::from_queue(&queue(&[("a1", 4)]));
        // The fixture queue's years run 2015, 2016, ... so the mean sits around there.
        let near = track("c1", "a-nobody", 2016);
        let far = track("c2", "a-nobody", 1964);
        assert!(score(&seed, &near) > score(&seed, &far));
    }

    #[test]
    fn popularity_only_breaks_a_tie() {
        let seed = RadioSeed::from_queue(&queue(&[("a1", 4)]));
        let mut popular = track("c1", "a-nobody", 2016);
        popular.meta.popularity = 100;
        let unpopular = track("c2", "a-nobody", 2016);
        assert!(score(&seed, &popular) > score(&seed, &unpopular));
        // ... but never enough to beat an artist the queue actually leans on.
        let known = track("c3", "a1", 2016);
        assert!(score(&seed, &known) > score(&seed, &popular));
    }

    #[test]
    fn a_candidate_with_no_year_is_neither_rewarded_nor_punished_to_zero() {
        let seed = RadioSeed::from_queue(&queue(&[("a1", 4)]));
        let mut bare = track("c1", "a-nobody", 2016);
        bare.meta.release_year = None;
        let near = track("c2", "a-nobody", 2016);
        let far = track("c3", "a-nobody", 1900);
        assert!(score(&seed, &bare) < score(&seed, &near));
        assert!(score(&seed, &bare) > score(&seed, &far));
    }

    #[test]
    fn a_seed_with_no_era_scores_every_year_the_same() {
        let mut tracks = queue(&[("a1", 2)]);
        for track in &mut tracks {
            track.meta.release_year = None;
        }
        let seed = RadioSeed::from_queue(&tracks);
        let old = track("c1", "a-nobody", 1950);
        let new = track("c2", "a-nobody", 2026);
        assert_eq!(score(&seed, &old), score(&seed, &new));
    }
}
