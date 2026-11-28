use std::time::Duration;

use quick_xml::Reader;
use quick_xml::events::Event;

/// The parts of a DASH MPD that `tidlers`' own parser does not expose.
///
/// `tidlers` reads `SegmentTemplate`'s `initialization`, `media`, `timescale`,
/// `duration` and `startNumber` attributes and nothing else (its
/// `parse_dash_manifest`, verified against the 0.6.0 source) — in particular
/// **not** `SegmentTimeline`'s `<S>` entries, **not** `MPD@mediaPresentationDuration`
/// and **not** `Representation@audioSamplingRate`. Without at least one of the
/// first two there is no way to know how many segments the stream has, let
/// alone which one holds a given second, so hi-res playback and DASH seeking
/// both need them. Hence this parser, over the manifest XML `tidlers` hands
/// back verbatim in `manifest_raw`, reading only those three things and
/// leaving everything else to `tidlers`.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct MpdInfo {
    /// `SegmentTemplate@timescale`, the unit of every tick below. Absent means
    /// 1 (the DASH default: ticks are seconds).
    pub timescale: Option<u32>,
    /// `SegmentTimeline`'s `<S>` entries, expanded over their `r` repeats, in
    /// play order. Empty when the manifest has no timeline.
    pub segment_ticks: Vec<u64>,
    /// `SegmentTemplate@duration`: one fixed length for every segment, the
    /// alternative to a timeline.
    pub segment_duration_ticks: Option<u64>,
    pub presentation_duration: Option<Duration>,
    pub audio_sampling_rate: Option<u32>,
}

/// Reads the manifest. Never fails on an unexpected document: anything it does
/// not recognise is simply not filled in, and the caller decides whether what
/// it got is enough to play (`super::stream::to_dash_stream`).
pub(crate) fn parse_mpd(xml: &str) -> MpdInfo {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut info = MpdInfo::default();
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => match e.name().as_ref() {
                b"MPD" => {
                    if let Some(value) = attribute(&e, b"mediaPresentationDuration") {
                        info.presentation_duration = parse_iso_duration(&value);
                    }
                }
                b"Representation" => {
                    if let Some(value) = attribute(&e, b"audioSamplingRate") {
                        info.audio_sampling_rate = value.parse().ok();
                    }
                }
                b"SegmentTemplate" => {
                    if let Some(value) = attribute(&e, b"timescale") {
                        info.timescale = value.parse().ok();
                    }
                    if let Some(value) = attribute(&e, b"duration") {
                        info.segment_duration_ticks = value.parse().ok();
                    }
                }
                b"S" => {
                    let Some(duration) = attribute(&e, b"d").and_then(|v| v.parse::<u64>().ok())
                    else {
                        continue;
                    };
                    let repeats = attribute(&e, b"r")
                        .and_then(|v| v.parse::<i64>().ok())
                        // A negative `r` means "repeat until the period ends",
                        // which only happens in a live manifest; TIDAL's are
                        // static, so treating it as "no repeat" is safer than
                        // inventing a count.
                        .map(|r| r.max(0) as u64)
                        .unwrap_or(0);
                    for _ in 0..=repeats {
                        info.segment_ticks.push(duration);
                    }
                }
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    info
}

fn attribute(element: &quick_xml::events::BytesStart<'_>, name: &[u8]) -> Option<String> {
    element
        .attributes()
        .flatten()
        .find(|attr| attr.key.as_ref() == name)
        .map(|attr| String::from_utf8_lossy(&attr.value).into_owned())
}

/// The `PnYnMnDTnHnMnS` subset DASH actually uses for a static audio period:
/// hours, minutes and fractional seconds (e.g. `PT4M33.12S`). Anything with a
/// year/month/day part is not something a track manifest produces, and is
/// rejected rather than guessed at.
fn parse_iso_duration(text: &str) -> Option<Duration> {
    let time = text.strip_prefix("PT")?;
    let mut seconds = 0f64;
    let mut number = String::new();
    for ch in time.chars() {
        match ch {
            '0'..='9' | '.' => number.push(ch),
            'H' | 'M' | 'S' => {
                let value: f64 = number.parse().ok()?;
                number.clear();
                seconds += match ch {
                    'H' => value * 3_600.0,
                    'M' => value * 60.0,
                    _ => value,
                };
            }
            _ => return None,
        }
    }
    if !number.is_empty() {
        return None; // a trailing number with no unit: not a duration
    }
    Some(Duration::from_secs_f64(seconds))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shaped like TIDAL's hi-res manifests (and like ffmpeg's `-f dash`
    /// output, which the `audio-engine` fixture set was made with): one audio
    /// representation, `SegmentTemplate` with a `SegmentTimeline`.
    const TIMELINE_MPD: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" profiles="urn:mpeg:dash:profile:isoff-live:2011"
     type="static" mediaPresentationDuration="PT3M33.5S" minBufferTime="PT2.0S">
  <Period id="0" start="PT0.0S">
    <AdaptationSet id="0" contentType="audio" mimeType="audio/mp4">
      <Representation id="0" codecs="flac" bandwidth="1411000" audioSamplingRate="96000">
        <SegmentTemplate timescale="96000" initialization="init.mp4" media="seg-$Number$.m4s"
                         startNumber="1">
          <SegmentTimeline>
            <S t="0" d="384000" r="2" />
            <S d="192000" />
          </SegmentTimeline>
        </SegmentTemplate>
      </Representation>
    </AdaptationSet>
  </Period>
</MPD>"#;

    #[test]
    fn reads_the_segment_timeline_expanding_repeats() {
        let info = parse_mpd(TIMELINE_MPD);
        assert_eq!(
            info.segment_ticks,
            vec![384_000, 384_000, 384_000, 192_000],
            "r=\"2\" means two *more* of the same, so four segments in total"
        );
        assert_eq!(info.timescale, Some(96_000));
        assert_eq!(info.audio_sampling_rate, Some(96_000));
        assert_eq!(
            info.presentation_duration,
            Some(Duration::from_secs_f64(213.5))
        );
        assert_eq!(info.segment_duration_ticks, None);
    }

    #[test]
    fn reads_a_fixed_segment_duration_when_there_is_no_timeline() {
        let xml = r#"<MPD mediaPresentationDuration="PT10S">
  <Period><AdaptationSet><Representation audioSamplingRate="44100">
    <SegmentTemplate timescale="44100" duration="176400" initialization="i.mp4"
                     media="s-$Number$.m4s" startNumber="1" />
  </Representation></AdaptationSet></Period>
</MPD>"#;
        let info = parse_mpd(xml);
        assert!(info.segment_ticks.is_empty());
        assert_eq!(info.segment_duration_ticks, Some(176_400));
        assert_eq!(info.presentation_duration, Some(Duration::from_secs(10)));
    }

    #[test]
    fn a_document_with_nothing_useful_parses_to_nothing_useful() {
        let info = parse_mpd("<MPD></MPD>");
        assert_eq!(info, MpdInfo::default());
    }

    #[test]
    fn malformed_xml_does_not_panic() {
        let info = parse_mpd("<MPD><Period><SegmentTemplate timescale=");
        assert_eq!(info.segment_ticks.len(), 0);
    }

    #[test]
    fn iso_durations_cover_hours_minutes_and_fractional_seconds() {
        assert_eq!(parse_iso_duration("PT4.0S"), Some(Duration::from_secs(4)));
        assert_eq!(
            parse_iso_duration("PT1M23.5S"),
            Some(Duration::from_secs_f64(83.5))
        );
        assert_eq!(
            parse_iso_duration("PT1H0M1S"),
            Some(Duration::from_secs(3_601))
        );
        assert_eq!(parse_iso_duration("P1DT4S"), None, "no date part support");
        assert_eq!(parse_iso_duration("PT12"), None, "no unit");
        assert_eq!(parse_iso_duration("4S"), None, "no PT prefix");
    }
}
