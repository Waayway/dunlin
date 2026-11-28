use std::sync::Arc;

use app_core::{BoxFuture, CoreError, QualityPreference, ResolvedStream, StreamResolver, TrackId};
use tidlers::client::models::playback::AudioQuality;
use tidlers::client::models::track::config::TrackPlaybackInfoConfig;

use crate::client_handle::ClientHandle;
use crate::playback::error::classify_playback_error;
use crate::playback::manifest::{ManifestOutcome, map_manifest, quality_rank};

/// TIDAL's own quality tiers, highest first. A resolve attempt starts at the tier its
/// `QualityPreference` asks for and walks down this chain only when a tier fails to
/// answer with something playable: an error, no manifest, a DASH manifest too thin to
/// play (see `playback::dash`), or a quality below what that attempt asked for (TIDAL
/// can silently downgrade for account/content reasons). A hi-res DASH answer is now
/// played, not walked past — that is the whole point of this slice.
///
/// So `QualityPreference::Max` gives the owner's "max available per track, auto fallback
/// to Lossless", and `QualityPreference::Lossless` is the escape hatch that skips the
/// hi-res tier (and therefore DASH) altogether.
const CHAIN: [AudioQuality; 4] = [
    AudioQuality::HiResLossless,
    AudioQuality::Lossless,
    AudioQuality::High,
    AudioQuality::Low,
];

fn start_index(preference: QualityPreference) -> usize {
    match preference {
        QualityPreference::Max => 0,
        QualityPreference::Lossless => 1,
        QualityPreference::High => 2,
        QualityPreference::Low => 3,
    }
}

/// `app_core::StreamResolver` over the track playback-info endpoint
/// (`get_track_postpaywall_playback_info`). Pure mapping (`manifest.rs`) and error
/// classification (`error.rs`) are unit tested; the HTTP round trip and the fallback
/// chain's end-to-end behavior against a real account are not — `tidlers`' base URLs are
/// not overridable (see `docs/research/tidal-library-notes.md`), so no mock server is
/// possible, matching every other `tidal-api` orchestration method.
pub struct TidalStreamResolver {
    handle: Arc<ClientHandle>,
}

impl TidalStreamResolver {
    pub fn new(handle: Arc<ClientHandle>) -> Self {
        Self { handle }
    }
}

impl StreamResolver for TidalStreamResolver {
    fn resolve(
        &self,
        track: TrackId,
        preference: QualityPreference,
    ) -> BoxFuture<'_, Result<ResolvedStream, CoreError>> {
        Box::pin(async move {
            let track_id = track.as_str().to_string();
            let mut best: Option<ResolvedStream> = None;

            for (index, tier) in CHAIN.iter().enumerate().skip(start_index(preference)) {
                let expected_rank = (CHAIN.len() - 1 - index) as u8;

                let response = self
                    .handle
                    .call_raw(|client| {
                        let track_id = track_id.clone();
                        let config = TrackPlaybackInfoConfig {
                            audio_quality: Some(tier.clone()),
                            ..Default::default()
                        };
                        async move {
                            client
                                .get_track_postpaywall_playback_info(track_id, Some(config))
                                .await
                        }
                    })
                    .await
                    .map_err(classify_playback_error)?;

                match map_manifest(&response) {
                    Some(ManifestOutcome::UnusableDash) => {
                        tracing::warn!(
                            tier = %tier,
                            "dash manifest did not describe its segments well enough to \
                             play; falling back to the next tier"
                        );
                    }
                    Some(ManifestOutcome::Resolved(resolved)) => {
                        let actual_rank = quality_rank(resolved.quality);
                        if actual_rank >= expected_rank {
                            return Ok(resolved);
                        }
                        tracing::info!(
                            tier = %tier,
                            quality = ?resolved.quality,
                            "tidal served a lower quality than requested; continuing the \
                             fallback chain"
                        );
                        if best
                            .as_ref()
                            .is_none_or(|b| quality_rank(b.quality) <= actual_rank)
                        {
                            best = Some(resolved);
                        }
                    }
                    None => {
                        tracing::warn!(
                            tier = %tier,
                            "playback info response carried no usable manifest"
                        );
                    }
                }
            }

            best.ok_or_else(|| {
                CoreError::Unavailable(
                    "tidal did not return a playable stream in any quality tier".to_string(),
                )
            })
        })
    }
}
