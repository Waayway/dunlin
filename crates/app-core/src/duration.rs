use std::fmt;
use std::time::Duration as StdDuration;

/// A track or playback position, in whole seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct TrackDuration(StdDuration);

impl TrackDuration {
    pub const ZERO: Self = Self(StdDuration::ZERO);

    pub fn from_secs(secs: u64) -> Self {
        Self(StdDuration::from_secs(secs))
    }

    pub fn as_secs(&self) -> u64 {
        self.0.as_secs()
    }

    pub fn as_std(&self) -> StdDuration {
        self.0
    }
}

impl fmt::Display for TrackDuration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let total = self.0.as_secs();
        write!(f, "{}:{:02}", total / 60, total % 60)
    }
}

impl From<StdDuration> for TrackDuration {
    fn from(value: StdDuration) -> Self {
        Self(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_as_minutes_and_seconds() {
        assert_eq!(TrackDuration::from_secs(65).to_string(), "1:05");
        assert_eq!(TrackDuration::from_secs(9).to_string(), "0:09");
        assert_eq!(TrackDuration::from_secs(600).to_string(), "10:00");
    }

    #[test]
    fn zero_is_zero_seconds() {
        assert_eq!(TrackDuration::ZERO.as_secs(), 0);
    }
}
