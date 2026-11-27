use app_core::{Quality, ReplayGainTags, ResolvedStream, StreamSource};
use tidlers::client::models::track::playback::{ParsedTrackManifest, TrackPlaybackInfoResponse};

use crate::mapping::quality::map_quality;

/// What a playback-info response resolves to: a playable BTS stream, or a DASH manifest
/// (hi-res — out of scope this slice, see `docs/research/audio-engine-notes.md`; the
/// resolver falls back past it instead of returning it).
pub(crate) enum ManifestOutcome {
    Resolved(ResolvedStream),
    Dash,
}

/// `None` only when TIDAL answers 200 with no manifest at all (an unexpected response
/// shape, not something observed — the resolver logs and moves on to the next tier).
pub(crate) fn map_manifest(response: &TrackPlaybackInfoResponse) -> Option<ManifestOutcome> {
    match response.manifest_parsed.as_ref()? {
        ParsedTrackManifest::Dash(_) => Some(ManifestOutcome::Dash),
        ParsedTrackManifest::Json(json) => {
            let url = json.urls.first()?.clone();
            Some(ManifestOutcome::Resolved(ResolvedStream {
                source: StreamSource::Url(url),
                quality: map_quality(&response.audio_quality),
                codec: json.codecs.clone(),
                sample_rate: response.sample_rate,
                bit_depth: response.bit_depth.and_then(|bits| u8::try_from(bits).ok()),
                replay_gain: replay_gain_tags(response),
            }))
        }
    }
}

/// `tidlers` defaults every ReplayGain field to `0.0` when TIDAL omits it (see
/// `TrackPlaybackInfoResponse`'s own doc comment), which is indistinguishable from a
/// genuine zero — but a real gain is essentially never exactly `0.0 dB` with a `0.0`
/// peak at the same time, so "both fields zero" is treated as "absent" rather than
/// "silence".
pub(crate) fn replay_gain_tags(response: &TrackPlaybackInfoResponse) -> Option<ReplayGainTags> {
    let has_track = response.track_replay_gain != 0.0 || response.track_peak_amplitude != 0.0;
    let has_album = response.album_replay_gain != 0.0 || response.album_peak_amplitude != 0.0;
    if !has_track && !has_album {
        return None;
    }
    Some(ReplayGainTags {
        track_gain_db: has_track.then_some(response.track_replay_gain as f32),
        track_peak: has_track.then_some(response.track_peak_amplitude as f32),
        album_gain_db: has_album.then_some(response.album_replay_gain as f32),
        album_peak: has_album.then_some(response.album_peak_amplitude as f32),
    })
}

/// Orders `Quality` tiers low to high, so the resolver can tell whether a response
/// matched, exceeded or fell short of the tier it asked for.
pub(crate) fn quality_rank(quality: Quality) -> u8 {
    match quality {
        Quality::Normal => 0,
        Quality::High => 1,
        Quality::Lossless => 2,
        Quality::HiRes => 3,
    }
}

#[cfg(test)]
mod tests {
    use tidlers::client::models::track::playback::{DashManifest, JsonTrackManifest};

    use super::*;

    fn base_response() -> TrackPlaybackInfoResponse {
        TrackPlaybackInfoResponse {
            track_id: 123,
            asset_presentation: "FULL".to_string(),
            audio_mode: "STEREO".to_string(),
            audio_quality: "LOSSLESS".to_string(),
            manifest_mime_type: "application/vnd.tidal.bts".to_string(),
            manifest_hash: "hash".to_string(),
            manifest: None,
            manifest_parsed: None,
            manifest_raw: None,
            bit_depth: Some(16),
            sample_rate: Some(44_100),
            album_replay_gain: 0.0,
            album_peak_amplitude: 0.0,
            track_replay_gain: 0.0,
            track_peak_amplitude: 0.0,
        }
    }

    #[test]
    fn json_manifest_maps_to_a_resolved_bts_stream() {
        let mut response = base_response();
        response.manifest_parsed = Some(ParsedTrackManifest::Json(JsonTrackManifest {
            mime_type: "audio/flac".to_string(),
            codecs: "flac".to_string(),
            encryption_type: "NONE".to_string(),
            urls: vec!["https://example.com/stream.flac".to_string()],
        }));

        let outcome = map_manifest(&response).expect("a manifest was present");
        let ManifestOutcome::Resolved(resolved) = outcome else {
            panic!("expected a resolved BTS stream")
        };
        assert_eq!(
            resolved.source,
            StreamSource::Url("https://example.com/stream.flac".to_string())
        );
        assert_eq!(resolved.quality, Quality::Lossless);
        assert_eq!(resolved.codec, "flac");
        assert_eq!(resolved.sample_rate, Some(44_100));
        assert_eq!(resolved.bit_depth, Some(16));
    }

    #[test]
    fn dash_manifest_is_reported_as_dash_not_resolved() {
        let mut response = base_response();
        response.audio_quality = "HI_RES_LOSSLESS".to_string();
        response.manifest_parsed = Some(ParsedTrackManifest::Dash(DashManifest {
            mime_type: "audio/mp4".to_string(),
            codecs: "flac".to_string(),
            urls: vec!["https://example.com/init.mp4".to_string()],
            bitrate: None,
            initialization_url: Some("https://example.com/init.mp4".to_string()),
            media_url_template: Some("https://example.com/seg_$Number$.mp4".to_string()),
            timescale: None,
            duration: None,
            start_number: None,
        }));

        assert!(matches!(
            map_manifest(&response),
            Some(ManifestOutcome::Dash)
        ));
    }

    #[test]
    fn no_manifest_at_all_is_none() {
        let response = base_response();
        assert!(map_manifest(&response).is_none());
    }

    #[test]
    fn a_json_manifest_with_no_urls_is_none() {
        let mut response = base_response();
        response.manifest_parsed = Some(ParsedTrackManifest::Json(JsonTrackManifest {
            mime_type: "audio/flac".to_string(),
            codecs: "flac".to_string(),
            encryption_type: "NONE".to_string(),
            urls: vec![],
        }));
        assert!(map_manifest(&response).is_none());
    }

    #[test]
    fn replay_gain_present_when_nonzero() {
        let mut response = base_response();
        response.track_replay_gain = -4.59;
        response.track_peak_amplitude = 0.942_267;
        let tags = replay_gain_tags(&response).expect("gain was present");
        assert_eq!(tags.track_gain_db, Some(-4.59));
        assert_eq!(tags.track_peak, Some(0.942_267));
        assert_eq!(tags.album_gain_db, None);
        assert_eq!(tags.album_peak, None);
    }

    #[test]
    fn replay_gain_absent_when_everything_defaulted_to_zero() {
        let response = base_response();
        assert_eq!(replay_gain_tags(&response), None);
    }

    #[test]
    fn quality_rank_orders_low_to_hires() {
        assert!(quality_rank(Quality::Normal) < quality_rank(Quality::High));
        assert!(quality_rank(Quality::High) < quality_rank(Quality::Lossless));
        assert!(quality_rank(Quality::Lossless) < quality_rank(Quality::HiRes));
    }
}
