/// The window a "most played" query counts over: everything at or after `since_unix`,
/// and — when `until_unix` is set — strictly before it.
///
/// A half-open range, so two neighbouring months cannot both claim a play recorded
/// exactly on the boundary. The history page asks for an open-ended "last 30 days"; the
/// My Activity page asks for one calendar month.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TopPeriod {
    pub since_unix: u64,
    pub until_unix: Option<u64>,
}

impl TopPeriod {
    /// Everything recorded since `since_unix`, up to now.
    pub fn since(since_unix: u64) -> Self {
        Self {
            since_unix,
            until_unix: None,
        }
    }

    /// `[start, end)`. An `end` at or before `start` is an empty window, which is what
    /// `contains` then reports (rather than silently swapping the two).
    pub fn range(start_unix: u64, end_unix: u64) -> Self {
        Self {
            since_unix: start_unix,
            until_unix: Some(end_unix),
        }
    }

    pub fn contains(&self, played_at: u64) -> bool {
        played_at >= self.since_unix && self.until_unix.is_none_or(|end| played_at < end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_open_ended_period_has_no_upper_bound() {
        let period = TopPeriod::since(100);
        assert!(!period.contains(99));
        assert!(period.contains(100));
        assert!(period.contains(u64::MAX));
    }

    #[test]
    fn a_range_is_half_open() {
        let period = TopPeriod::range(100, 200);
        assert!(!period.contains(99));
        assert!(period.contains(100));
        assert!(period.contains(199));
        assert!(!period.contains(200));
    }

    #[test]
    fn an_inverted_range_contains_nothing() {
        let period = TopPeriod::range(200, 100);
        assert!(!period.contains(150));
        assert!(!period.contains(200));
    }
}
