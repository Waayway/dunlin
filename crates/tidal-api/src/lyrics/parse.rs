use std::time::Duration;

use app_core::{LyricLine, Lyrics};

use super::timestamp;

/// Turns a TIDAL lyrics response's two text fields into one `Lyrics`.
///
/// The synced `subtitles` blob wins whenever it parses into at least one line; otherwise
/// the plain `lyrics` text is used. `None` when neither carries anything — which is how
/// "TIDAL answered, but this track has no lyrics" reaches the UI.
pub fn to_lyrics(
    provider: Option<String>,
    subtitles: Option<&str>,
    plain: Option<&str>,
) -> Option<Lyrics> {
    let provider = provider.filter(|name| !name.trim().is_empty());
    if let Some(subtitles) = subtitles {
        let lines = parse_synced(subtitles);
        if !lines.is_empty() {
            return Some(Lyrics {
                lines,
                synced: true,
                provider,
            });
        }
    }
    let lines = parse_plain(plain?);
    (!lines.is_empty()).then_some(Lyrics {
        lines,
        synced: false,
        provider,
    })
}

/// Parses an LRC-style synced blob into timestamped lines, sorted by time.
///
/// Upholds `Lyrics`' invariant: every returned line carries a `Some(time)` and the
/// sequence is non-decreasing, so `Lyrics::current_line` can binary search it.
///
/// - a line may carry several stamps (`[00:01.00][01:30.00]Refrain`), which yields one
///   output line per stamp — that is how LRC writes a repeated refrain;
/// - a line with no usable stamp is **kept**, text verbatim, at the stamp of the last
///   stamped line above it (zero if it came first), rather than dropped — malformed
///   input should cost the user a misplaced line, not a missing one;
/// - a blank line with no stamp is dropped (it carries nothing), while a *stamped* line
///   with empty text is kept, since that is how an instrumental gap is written;
/// - the sort is stable, so same-stamp lines (and a kept malformed line) keep the order
///   they had in the source.
pub fn parse_synced(subtitles: &str) -> Vec<LyricLine> {
    let mut lines: Vec<(Duration, String)> = Vec::new();
    let mut inherited = Duration::ZERO;

    for source in strip_bom(subtitles).split('\n') {
        let source = source.strip_suffix('\r').unwrap_or(source);
        let (stamps, text) = stamps_of(source);
        if stamps.is_empty() {
            if !text.trim().is_empty() {
                lines.push((inherited, text.trim_end().to_string()));
            }
            continue;
        }
        if let Some(latest) = stamps.iter().max() {
            inherited = *latest;
        }
        let text = text.trim().to_string();
        for stamp in stamps {
            lines.push((stamp, text.clone()));
        }
    }

    lines.sort_by_key(|(stamp, _)| *stamp);
    lines
        .into_iter()
        .map(|(stamp, text)| LyricLine::synced(stamp, text))
        .collect()
}

/// Parses a plain-text lyric into untimed lines. Blank lines *between* verses are kept
/// (they are the only stanza break plain lyrics have); leading and trailing blank lines
/// are not.
pub fn parse_plain(text: &str) -> Vec<LyricLine> {
    let mut lines: Vec<&str> = strip_bom(text)
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line).trim_end())
        .collect();
    while lines.first().is_some_and(|line| line.trim().is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    lines.into_iter().map(LyricLine::plain).collect()
}

/// Every stamp at the start of `source`, plus whatever follows them.
fn stamps_of(source: &str) -> (Vec<Duration>, &str) {
    let mut stamps = Vec::new();
    let mut rest = source;
    while let Some((stamp, tail)) = timestamp::strip_one(rest) {
        stamps.push(stamp);
        rest = tail;
    }
    (stamps, rest)
}

/// A UTF-8 BOM at the very start of the blob, which TIDAL's provider text has been
/// reported to carry, is a zero-width character that would otherwise end up inside the
/// first line's text (or break its leading `[`).
fn strip_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(lines: &[LyricLine]) -> Vec<(Option<u64>, &str)> {
        lines
            .iter()
            .map(|line| {
                (
                    line.time.map(|time| time.as_millis() as u64),
                    line.text.as_str(),
                )
            })
            .collect()
    }

    #[test]
    fn a_plain_synced_blob_parses_in_order() {
        let lines = parse_synced("[00:01.00]One\n[00:05.50]Two\n[01:00.00]Three");
        assert_eq!(
            pairs(&lines),
            vec![
                (Some(1_000), "One"),
                (Some(5_500), "Two"),
                (Some(60_000), "Three"),
            ]
        );
        assert!(lines.iter().all(|line| line.time.is_some()));
    }

    #[test]
    fn out_of_order_stamps_are_sorted() {
        let lines = parse_synced("[01:00.00]Last\n[00:01.00]First\n[00:30.00]Middle");
        assert_eq!(
            pairs(&lines),
            vec![
                (Some(1_000), "First"),
                (Some(30_000), "Middle"),
                (Some(60_000), "Last"),
            ]
        );
    }

    #[test]
    fn several_stamps_on_one_line_become_several_lines() {
        let lines = parse_synced("[00:10.00][01:10.00][02:10.00]Refrain\n[00:40.00]Verse");
        assert_eq!(
            pairs(&lines),
            vec![
                (Some(10_000), "Refrain"),
                (Some(40_000), "Verse"),
                (Some(70_000), "Refrain"),
                (Some(130_000), "Refrain"),
            ]
        );
    }

    #[test]
    fn a_missing_fractional_part_is_fine() {
        let lines = parse_synced("[00:01]One\n[00:02.5]Two");
        assert_eq!(
            pairs(&lines),
            vec![(Some(1_000), "One"), (Some(2_500), "Two")]
        );
    }

    #[test]
    fn crlf_line_endings_leave_no_carriage_return_in_the_text() {
        let lines = parse_synced("[00:01.00]One\r\n[00:02.00]Two\r\n");
        assert_eq!(
            pairs(&lines),
            vec![(Some(1_000), "One"), (Some(2_000), "Two")]
        );
    }

    #[test]
    fn a_bom_does_not_break_the_first_line() {
        let lines = parse_synced("\u{feff}[00:01.00]One\n[00:02.00]Two");
        assert_eq!(
            pairs(&lines),
            vec![(Some(1_000), "One"), (Some(2_000), "Two")]
        );
    }

    #[test]
    fn blank_lines_are_dropped_but_a_stamped_empty_line_is_a_gap() {
        let lines = parse_synced("[00:01.00]One\n\n   \n[00:20.00]\n[00:30.00]Two\n");
        assert_eq!(
            pairs(&lines),
            vec![
                (Some(1_000), "One"),
                (Some(20_000), ""),
                (Some(30_000), "Two"),
            ]
        );
    }

    #[test]
    fn a_malformed_line_is_kept_at_the_stamp_above_it() {
        let lines = parse_synced("[00:01.00]One\nno stamp here\n[00:30.00]Two\n[ar:Nova Fenwick]");
        assert_eq!(
            pairs(&lines),
            vec![
                (Some(1_000), "One"),
                (Some(1_000), "no stamp here"),
                (Some(30_000), "Two"),
                (Some(30_000), "[ar:Nova Fenwick]"),
            ]
        );
        // Still binary-searchable: non-decreasing, every line stamped.
        assert!(lines.windows(2).all(|pair| pair[0].time <= pair[1].time));
    }

    #[test]
    fn a_malformed_line_before_the_first_stamp_sorts_to_the_front() {
        let lines = parse_synced("Lyrics by someone\n[00:10.00]One");
        assert_eq!(
            pairs(&lines),
            vec![(Some(0), "Lyrics by someone"), (Some(10_000), "One")]
        );
    }

    #[test]
    fn a_blob_with_no_stamp_anywhere_parses_to_nothing_synced() {
        // Every line is malformed, so `to_lyrics` must not call this synced — it falls
        // through to the plain text instead (see `to_lyrics` tests below).
        let lines = parse_synced("");
        assert!(lines.is_empty());
        assert!(parse_synced("\n\n   \n").is_empty());
    }

    #[test]
    fn plain_text_keeps_interior_blank_lines_only() {
        let lines = parse_plain("\r\n\nFirst verse\nsecond line\n\nSecond verse\n\n\n");
        assert_eq!(
            pairs(&lines),
            vec![
                (None, "First verse"),
                (None, "second line"),
                (None, ""),
                (None, "Second verse"),
            ]
        );
    }

    #[test]
    fn plain_text_strips_a_bom_and_carriage_returns() {
        let lines = parse_plain("\u{feff}First\r\nSecond\r\n");
        assert_eq!(pairs(&lines), vec![(None, "First"), (None, "Second")]);
    }

    #[test]
    fn to_lyrics_prefers_the_synced_blob() {
        let lyrics = to_lyrics(
            Some("Provider".to_string()),
            Some("[00:01.00]Sung"),
            Some("Written"),
        )
        .expect("both fields are present");
        assert!(lyrics.synced);
        assert_eq!(lyrics.provider.as_deref(), Some("Provider"));
        assert_eq!(pairs(&lyrics.lines), vec![(Some(1_000), "Sung")]);
    }

    #[test]
    fn to_lyrics_falls_back_to_plain_text_when_there_are_no_stamps() {
        let lyrics = to_lyrics(None, Some("   \n\n"), Some("Written\nout")).expect("plain text");
        assert!(!lyrics.synced);
        assert_eq!(pairs(&lyrics.lines), vec![(None, "Written"), (None, "out")]);
    }

    #[test]
    fn to_lyrics_is_none_when_neither_field_carries_anything() {
        assert_eq!(to_lyrics(None, None, None), None);
        assert_eq!(to_lyrics(None, Some(""), Some("")), None);
        assert_eq!(to_lyrics(Some("P".to_string()), Some("\n"), None), None);
    }

    #[test]
    fn an_empty_provider_name_is_treated_as_absent() {
        let lyrics =
            to_lyrics(Some("  ".to_string()), Some("[00:01.00]One"), None).expect("a synced line");
        assert_eq!(lyrics.provider, None);
    }

    #[test]
    fn the_parsed_result_answers_current_line_correctly() {
        // The parser and `Lyrics::current_line` meeting: the thing the view relies on.
        let lyrics = to_lyrics(
            None,
            Some("[00:30.00]Chorus\n[00:05.00]Verse\n[00:00.50]Intro"),
            None,
        )
        .expect("synced");
        assert_eq!(lyrics.current_line(Duration::from_millis(0)), None);
        assert_eq!(lyrics.current_line(Duration::from_millis(500)), Some(0));
        assert_eq!(lyrics.current_line(Duration::from_secs(29)), Some(1));
        assert_eq!(lyrics.current_line(Duration::from_secs(30)), Some(2));
    }
}
