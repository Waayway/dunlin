use std::time::Duration;

use app_core::{DashSegments, DashStream};
use tidlers::client::models::track::playback::DashManifest;

use super::mpd::{MpdInfo, parse_mpd};

/// DASH's default timescale: ticks are seconds.
const DEFAULT_TIMESCALE: u32 = 1;
/// DASH's default `startNumber`.
const DEFAULT_START_NUMBER: u32 = 1;

/// Turns a parsed DASH manifest into a playable [`DashStream`], reading the
/// segment timeline out of the manifest XML (see [`super::mpd`] for why that
/// is necessary).
///
/// `None` when the manifest does not say enough to play: no init segment, no
/// media template, or no way to tell how many segments there are. The resolver
/// treats that as "this tier did not answer" and falls back, rather than
/// handing the engine a stream that would stop after one segment.
pub(crate) fn to_dash_stream(
    manifest: &DashManifest,
    raw_mpd: Option<&str>,
    fallback_sample_rate: Option<u32>,
) -> Option<DashStream> {
    let init_url = manifest.get_init_url()?.clone();
    let template = manifest.get_media_template()?.clone();
    if !is_absolute(&init_url) || !is_absolute(&template) {
        // A relative URL would need the MPD's own `BaseURL` (and the URL the
        // manifest was fetched from) to resolve; TIDAL's manifests carry
        // absolute CDN URLs, so this is a "not something we have seen" case
        // rather than a shape to guess at.
        tracing::warn!("dash manifest uses relative segment urls; cannot resolve them");
        return None;
    }

    let mpd = raw_mpd.map(parse_mpd).unwrap_or_default();
    let timescale = manifest
        .timescale
        .or(mpd.timescale)
        .unwrap_or(DEFAULT_TIMESCALE)
        .max(1);
    let segment_durations = segment_durations(manifest, &mpd, timescale)?;
    let total_duration = mpd
        .presentation_duration
        .or_else(|| Some(segment_durations.iter().sum()));

    Some(DashStream {
        init_url,
        segments: DashSegments::Template {
            template,
            start_number: manifest.start_number.unwrap_or(DEFAULT_START_NUMBER),
            count: segment_durations.len() as u32,
        },
        segment_durations,
        total_duration,
        sample_rate: mpd.audio_sampling_rate.or(fallback_sample_rate),
    })
}

/// Per-segment durations, from a `SegmentTimeline` when there is one, else
/// from a fixed `SegmentTemplate@duration` spread over the presentation's
/// total length.
fn segment_durations(
    manifest: &DashManifest,
    mpd: &MpdInfo,
    timescale: u32,
) -> Option<Vec<Duration>> {
    if !mpd.segment_ticks.is_empty() {
        return Some(
            mpd.segment_ticks
                .iter()
                .map(|ticks| ticks_to_duration(*ticks, timescale))
                .collect(),
        );
    }

    let fixed = manifest
        .duration
        .map(u64::from)
        .or(mpd.segment_duration_ticks)
        .filter(|ticks| *ticks > 0)?;
    let total = mpd.presentation_duration?;
    let segment = ticks_to_duration(fixed, timescale);
    if segment.is_zero() {
        return None;
    }

    let mut durations = Vec::new();
    let mut remaining = total;
    while !remaining.is_zero() {
        let this = segment.min(remaining);
        durations.push(this);
        remaining -= this;
    }
    (!durations.is_empty()).then_some(durations)
}

fn ticks_to_duration(ticks: u64, timescale: u32) -> Duration {
    Duration::from_secs_f64(ticks as f64 / f64::from(timescale))
}

fn is_absolute(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> DashManifest {
        DashManifest {
            mime_type: "audio/mp4".to_string(),
            codecs: "flac".to_string(),
            urls: vec![],
            bitrate: Some(1_411_000),
            initialization_url: Some("https://cdn.tidal.com/hr/init.mp4".to_string()),
            media_url_template: Some("https://cdn.tidal.com/hr/seg-$Number$.m4s".to_string()),
            timescale: Some(96_000),
            duration: None,
            start_number: Some(1),
        }
    }

    const TIMELINE_MPD: &str = r#"<MPD mediaPresentationDuration="PT4.5S">
  <Period><AdaptationSet mimeType="audio/mp4"><Representation codecs="flac" audioSamplingRate="96000">
    <SegmentTemplate timescale="96000" initialization="https://cdn.tidal.com/hr/init.mp4"
                     media="https://cdn.tidal.com/hr/seg-$Number$.m4s" startNumber="1">
      <SegmentTimeline><S t="0" d="192000" r="1" /><S d="96000" /></SegmentTimeline>
    </SegmentTemplate>
  </Representation></AdaptationSet></Period>
</MPD>"#;

    #[test]
    fn a_timeline_manifest_maps_segment_for_segment() {
        let stream = to_dash_stream(&manifest(), Some(TIMELINE_MPD), None).expect("playable");
        assert_eq!(stream.init_url, "https://cdn.tidal.com/hr/init.mp4");
        assert_eq!(
            stream.segments,
            DashSegments::Template {
                template: "https://cdn.tidal.com/hr/seg-$Number$.m4s".to_string(),
                start_number: 1,
                count: 3,
            }
        );
        assert_eq!(
            stream.segment_durations,
            vec![
                Duration::from_secs(2),
                Duration::from_secs(2),
                Duration::from_secs(1)
            ]
        );
        assert_eq!(stream.total_duration, Some(Duration::from_secs_f64(4.5)));
        assert_eq!(stream.sample_rate, Some(96_000));
    }

    #[test]
    fn a_fixed_duration_manifest_is_spread_over_the_presentation_length() {
        let mut manifest = manifest();
        manifest.timescale = Some(44_100);
        manifest.duration = Some(176_400); // 4s segments
        let mpd = r#"<MPD mediaPresentationDuration="PT10S"><Period /></MPD>"#;

        let stream = to_dash_stream(&manifest, Some(mpd), Some(44_100)).expect("playable");
        assert_eq!(
            stream.segment_durations,
            vec![
                Duration::from_secs(4),
                Duration::from_secs(4),
                Duration::from_secs(2)
            ],
            "the last segment is the remainder, not a full one"
        );
        assert_eq!(
            stream.sample_rate,
            Some(44_100),
            "no audioSamplingRate in this MPD: the response's rate is used"
        );
    }

    #[test]
    fn no_timeline_and_no_total_duration_is_not_playable() {
        let stream = to_dash_stream(&manifest(), Some("<MPD><Period /></MPD>"), None);
        assert!(
            stream.is_none(),
            "without a segment count the stream would stop after one segment"
        );
    }

    #[test]
    fn a_manifest_with_no_raw_xml_at_all_is_not_playable() {
        assert!(to_dash_stream(&manifest(), None, None).is_none());
    }

    #[test]
    fn relative_segment_urls_are_rejected() {
        let mut manifest = manifest();
        manifest.initialization_url = Some("init.mp4".to_string());
        manifest.media_url_template = Some("seg-$Number$.m4s".to_string());
        assert!(to_dash_stream(&manifest, Some(TIMELINE_MPD), None).is_none());
    }

    #[test]
    fn a_missing_template_is_not_playable() {
        let mut manifest = manifest();
        manifest.media_url_template = None;
        assert!(to_dash_stream(&manifest, Some(TIMELINE_MPD), None).is_none());
    }
}
