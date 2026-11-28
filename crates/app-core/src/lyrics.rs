use std::time::Duration;

use crate::LyricLine;

/// A track's lyrics, either timed line by line (`synced`) or as plain text.
///
/// **Invariant**, which every producer upholds and [`Lyrics::current_line`] relies on: in
/// a `synced` lyric every line carries a `Some(time)` and `lines` is sorted by it
/// (non-decreasing); in a plain lyric every line's `time` is `None`. A line in a synced
/// source that carried no usable timestamp of its own is kept — with its text verbatim —
/// at the timestamp of the line above it, rather than being dropped or left untimed,
/// which is what keeps the sequence monotone and therefore binary-searchable.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Lyrics {
    pub lines: Vec<LyricLine>,
    pub synced: bool,
    /// Who supplied them (TIDAL names a third-party provider), for the attribution line.
    pub provider: Option<String>,
}

impl Lyrics {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// The index of the line that is current at `position`: the last line whose
    /// timestamp is at or before it. `None` for a plain lyric, for an empty one, and for
    /// a position before the first line's timestamp (nothing is being sung yet).
    ///
    /// One binary search over `lines`, which the invariant above guarantees is sorted.
    pub fn current_line(&self, position: Duration) -> Option<usize> {
        if !self.synced {
            return None;
        }
        let past = self
            .lines
            .partition_point(|line| line.time.is_some_and(|time| time <= position));
        past.checked_sub(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(secs: u64) -> Duration {
        Duration::from_secs(secs)
    }

    fn synced(stamps: &[u64]) -> Lyrics {
        Lyrics {
            lines: stamps
                .iter()
                .map(|&at| LyricLine::synced(secs(at), format!("line at {at}")))
                .collect(),
            synced: true,
            provider: None,
        }
    }

    #[test]
    fn nothing_is_current_before_the_first_timestamp() {
        let lyrics = synced(&[5, 10, 15]);
        assert_eq!(lyrics.current_line(secs(0)), None);
        assert_eq!(lyrics.current_line(secs(4)), None);
    }

    #[test]
    fn a_line_becomes_current_exactly_at_its_timestamp() {
        let lyrics = synced(&[5, 10, 15]);
        assert_eq!(lyrics.current_line(secs(5)), Some(0));
        assert_eq!(lyrics.current_line(secs(9)), Some(0));
        assert_eq!(lyrics.current_line(secs(10)), Some(1));
    }

    #[test]
    fn the_last_line_stays_current_to_the_end_of_the_track() {
        let lyrics = synced(&[5, 10, 15]);
        assert_eq!(lyrics.current_line(secs(15)), Some(2));
        assert_eq!(lyrics.current_line(secs(9_999)), Some(2));
    }

    #[test]
    fn every_position_in_a_long_lyric_finds_the_line_a_linear_scan_would() {
        // The binary search has to agree with the obvious O(n) answer everywhere,
        // including on the boundaries and past the end.
        let stamps: Vec<u64> = (0..200).map(|index| index * 3 + 7).collect();
        let lyrics = synced(&stamps);
        for position in 0..(stamps.last().copied().unwrap_or(0) + 5) {
            let expected = stamps.iter().rposition(|&stamp| stamp <= position);
            assert_eq!(
                lyrics.current_line(secs(position)),
                expected,
                "position {position}"
            );
        }
    }

    #[test]
    fn repeated_timestamps_resolve_to_the_last_of_them() {
        let lyrics = synced(&[5, 5, 5, 20]);
        assert_eq!(lyrics.current_line(secs(5)), Some(2));
        assert_eq!(lyrics.current_line(secs(19)), Some(2));
        assert_eq!(lyrics.current_line(secs(20)), Some(3));
    }

    #[test]
    fn a_plain_lyric_never_has_a_current_line() {
        let lyrics = Lyrics {
            lines: vec![LyricLine::plain("just words"), LyricLine::plain("and more")],
            synced: false,
            provider: None,
        };
        assert_eq!(lyrics.current_line(secs(0)), None);
        assert_eq!(lyrics.current_line(secs(120)), None);
    }

    #[test]
    fn an_empty_lyric_has_no_current_line_and_reports_empty() {
        let lyrics = Lyrics::default();
        assert!(lyrics.is_empty());
        assert_eq!(lyrics.current_line(secs(0)), None);
    }

    #[test]
    fn sub_second_timestamps_are_distinguished() {
        let lyrics = Lyrics {
            lines: vec![
                LyricLine::synced(Duration::from_millis(1_500), "first"),
                LyricLine::synced(Duration::from_millis(1_800), "second"),
            ],
            synced: true,
            provider: None,
        };
        assert_eq!(lyrics.current_line(Duration::from_millis(1_499)), None);
        assert_eq!(lyrics.current_line(Duration::from_millis(1_500)), Some(0));
        assert_eq!(lyrics.current_line(Duration::from_millis(1_799)), Some(0));
        assert_eq!(lyrics.current_line(Duration::from_millis(1_800)), Some(1));
    }
}
