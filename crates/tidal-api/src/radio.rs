use std::sync::Arc;

use app_core::{BoxFuture, CoreError, RadioSource, Track, TrackId};

use crate::client_handle::ClientHandle;
use crate::mapping;

/// How many of the queue's seed tracks are actually asked about. Each one is a request,
/// and `app-radio` weights the queue towards its recent end anyway, so three is enough
/// to make a station playlist-aware without turning one click into a dozen calls.
const SEED_CAP: usize = 3;
/// Items per radio/mix request.
const PAGE_SIZE: u32 = 100;

/// `app_core::RadioSource` over `tidlers`: TIDAL's per-track radio for each seed, plus
/// the most recent seed's own mix, as the candidate pool `app-radio` ranks.
///
/// Both kinds are asked for because they answer different questions — a track's radio is
/// "more like this one", a track mix is "what TIDAL built around it" — and a station
/// ranked over both is less likely to be the same twenty tracks the user already knows.
/// Shares the `ClientHandle` with `TidalCatalog`, so it always sees the session's
/// current token.
pub struct TidalRadio {
    handle: Arc<ClientHandle>,
}

impl TidalRadio {
    pub fn new(handle: Arc<ClientHandle>) -> Self {
        Self { handle }
    }

    /// One seed's radio station. Errors are logged and swallowed: a station is built
    /// from several endpoints, and one of them failing is a smaller station, not a
    /// failed click.
    async fn track_radio(&self, seed: &TrackId) -> Vec<Track> {
        let id = seed.as_str().to_string();
        match self
            .handle
            .call(|client| {
                let id = id.clone();
                async move { client.get_track_radio(id, Some(PAGE_SIZE), Some(0)).await }
            })
            .await
        {
            Ok(response) => response
                .items
                .iter()
                .map(mapping::track::map_track)
                .collect(),
            Err(error) => {
                tracing::debug!(track_id = %id, error = %error, "no track radio for this seed");
                Vec::new()
            }
        }
    }

    /// The seed's track mix: one call for the mix id, one for its items.
    async fn track_mix(&self, seed: &TrackId) -> Vec<Track> {
        let id = seed.as_str().to_string();
        let mix = match self
            .handle
            .call(|client| {
                let id = id.clone();
                async move { client.get_track_mix(id, Some(1), Some(0)).await }
            })
            .await
        {
            Ok(response) => response.id,
            Err(error) => {
                tracing::debug!(track_id = %id, error = %error, "no track mix for this seed");
                return Vec::new();
            }
        };
        match self
            .handle
            .call(|client| {
                let mix = mix.clone();
                async move { client.get_mix_tracks(mix, Some(PAGE_SIZE), Some(0)).await }
            })
            .await
        {
            Ok(response) => response
                .items
                .iter()
                .map(mapping::track::map_track)
                .collect(),
            Err(error) => {
                tracing::debug!(mix_id = %mix, error = %error, "could not read the mix items");
                Vec::new()
            }
        }
    }
}

impl RadioSource for TidalRadio {
    /// Candidates for the first [`SEED_CAP`] seeds, radio and mix together, duplicates
    /// and seed tracks included — `app_radio::station` is what dedupes and filters.
    ///
    /// Only an *empty* result from every endpoint is reported as an error, and only when
    /// there were seeds to ask about: an empty candidate list would otherwise look like
    /// "TIDAL knows nothing about your queue" when it really means "every call failed".
    fn candidates(&self, seeds: Vec<TrackId>) -> BoxFuture<'_, Result<Vec<Track>, CoreError>> {
        Box::pin(async move {
            if seeds.is_empty() {
                return Ok(Vec::new());
            }
            let asked: Vec<TrackId> = seeds.into_iter().take(SEED_CAP).collect();
            tracing::info!(seeds = asked.len(), "tidal radio candidates");
            let mut candidates = Vec::new();
            for seed in &asked {
                candidates.extend(self.track_radio(seed).await);
            }
            if let Some(first) = asked.first() {
                candidates.extend(self.track_mix(first).await);
            }
            if candidates.is_empty() {
                return Err(CoreError::Other(
                    "TIDAL returned no radio candidates for this queue".to_string(),
                ));
            }
            Ok(candidates)
        })
    }
}
