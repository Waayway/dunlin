use app_core::{CatalogFilter, CoreError, RadioSource, Track};

use crate::seed::RadioSeed;
use crate::station::{StationLimits, station};

/// How many of a seed's tracks are offered to the [`RadioSource`] as candidates to ask
/// about. The source decides how many of them it actually queries (`TidalRadio` takes
/// three); handing it a few more costs nothing and lets a different source be broader.
pub const SEED_TRACKS: usize = 5;

/// The whole "build a station" step: candidates for `seed`'s own most recently played
/// tracks, ranked and laid out with [`station`]. Shared by every caller that turns a
/// seed into tracks worth queuing — the manual "Start radio" action and the automatic
/// autoplay trigger both call this rather than each doing their own fetch-then-rank.
///
/// `Ok(Vec::new())`, not an error, when every candidate was already queued or filtered
/// out: the caller decides what "nothing to add" means for it.
pub async fn build_station(
    source: &dyn RadioSource,
    seed: &RadioSeed,
    filter: &CatalogFilter,
    limits: StationLimits,
) -> Result<Vec<Track>, CoreError> {
    let candidates = source.candidates(seed.seed_tracks(SEED_TRACKS)).await?;
    Ok(station(seed, candidates, filter, limits))
}

#[cfg(test)]
mod tests {
    use app_core::{BoxFuture, TrackId};

    use super::*;
    use crate::fixtures::{candidate, queue};

    struct FakeSource(Vec<Track>);

    impl RadioSource for FakeSource {
        fn candidates(&self, seeds: Vec<TrackId>) -> BoxFuture<'_, Result<Vec<Track>, CoreError>> {
            let candidates = self.0.clone();
            Box::pin(async move {
                if seeds.is_empty() {
                    return Ok(Vec::new());
                }
                Ok(candidates)
            })
        }
    }

    #[test]
    fn builds_a_ranked_station_from_the_sources_candidates() {
        let seed = RadioSeed::from_queue(&queue(&[("a1", 3)]));
        let source = FakeSource(vec![candidate("c1", "a-new", 2016)]);
        let station = pollster::block_on(build_station(
            &source,
            &seed,
            &CatalogFilter::default(),
            StationLimits::default(),
        ))
        .unwrap();
        assert_eq!(station.len(), 1);
        assert_eq!(station[0].id.as_str(), "c1");
    }

    #[test]
    fn an_empty_seed_asks_the_source_for_nothing() {
        let seed = RadioSeed::from_queue(&[]);
        let source = FakeSource(vec![candidate("c1", "a-new", 2016)]);
        let station = pollster::block_on(build_station(
            &source,
            &seed,
            &CatalogFilter::default(),
            StationLimits::default(),
        ))
        .unwrap();
        assert!(station.is_empty(), "an empty seed must not fetch anything");
    }

    #[test]
    fn a_source_error_propagates() {
        struct FailingSource;
        impl RadioSource for FailingSource {
            fn candidates(
                &self,
                _seeds: Vec<TrackId>,
            ) -> BoxFuture<'_, Result<Vec<Track>, CoreError>> {
                Box::pin(async { Err(CoreError::Unavailable("no network".to_string())) })
            }
        }
        let seed = RadioSeed::from_queue(&queue(&[("a1", 2)]));
        let result = pollster::block_on(build_station(
            &FailingSource,
            &seed,
            &CatalogFilter::default(),
            StationLimits::default(),
        ));
        assert!(result.is_err());
    }
}
