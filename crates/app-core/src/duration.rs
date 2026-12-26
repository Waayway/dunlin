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

impl TrackDuration {
    /// "4:07", or "1:02:33" once there is an hour to carry (F-16: the one clock, so the
    /// desktop and the phone cannot show two different readings of the same track).
    pub fn label(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for TrackDuration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let total = self.0.as_secs();
        let hours = total / 3_600;
        let minutes = (total % 3_600) / 60;
        let seconds = total % 60;
        if hours > 0 {
            write!(f, "{hours}:{minutes:02}:{seconds:02}")
        } else {
            write!(f, "{minutes}:{seconds:02}")
        }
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
    fn carries_an_hour_once_there_is_one() {
        assert_eq!(TrackDuration::from_secs(3_753).to_string(), "1:02:33");
        assert_eq!(TrackDuration::from_secs(3_600).to_string(), "1:00:00");
        assert_eq!(TrackDuration::from_secs(7_200).label(), "2:00:00");
    }

    #[test]
    fn zero_is_zero_seconds() {
        assert_eq!(TrackDuration::ZERO.as_secs(), 0);
    }
}
