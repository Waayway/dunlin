use app_core::{BoxFuture, CoreError, RadioSource, Track, TrackId};

use crate::data::build_tracks;
use crate::sim::Sim;

/// Radio candidates from the fixture catalog: every fixture track, in fixture order,
/// deliberately including the seed tracks themselves and a duplicate of the first
/// candidate.
///
/// Both of those are what a real radio/mix response looks like (the seed track is
/// usually item one, and two endpoints queried for two seeds overlap), so `--fake` mode
/// exercises `app_radio::station`'s dedupe rather than a tidier list than TIDAL sends.
#[derive(Debug, Default, Clone, Copy)]
pub struct FakeRadio {
    sim: Sim,
}

impl FakeRadio {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_sim(sim: Sim) -> Self {
        Self { sim }
    }
}

impl RadioSource for FakeRadio {
    fn candidates(&self, seeds: Vec<TrackId>) -> BoxFuture<'_, Result<Vec<Track>, CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            if seeds.is_empty() {
                return Ok(Vec::new());
            }
            sim.check().await?;
            let mut candidates = build_tracks();
            if let Some(first) = candidates.first().cloned() {
                candidates.push(first);
            }
            Ok(candidates)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_seeds_means_no_request_and_no_candidates() {
        let candidates = pollster::block_on(FakeRadio::new().candidates(Vec::new()));
        assert_eq!(candidates.expect("no failure configured").len(), 0);
    }

    #[test]
    fn the_fixture_candidates_repeat_a_track_so_dedupe_is_exercised() {
        let seeds = vec![TrackId::new("whatever")];
        let candidates =
            pollster::block_on(FakeRadio::new().candidates(seeds)).expect("no failure configured");
        assert!(candidates.len() > build_tracks().len());
        assert_eq!(candidates[0].id, candidates[candidates.len() - 1].id);
    }
}
