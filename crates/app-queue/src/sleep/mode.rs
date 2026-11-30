use std::time::Duration;

/// What the sleep timer is counting down to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SleepMode {
    /// A plain countdown, measured from the moment the timer was armed.
    After(Duration),
    /// Stop when the track that is playing finishes. The end of the track is the
    /// player's own business, so the timer learns the remaining time on every tick
    /// (`SleepTick::track_remaining`) rather than fixing a deadline when it is armed —
    /// a seek, a skip or a pause all move it, and all of them should.
    EndOfTrack,
}

impl SleepMode {
    /// The rows the sleep menu offers, in the order they are shown: the master plan's
    /// 5/15/30/45/60 minutes, then "End of track".
    pub const PRESETS: [Self; 6] = [
        Self::After(Duration::from_secs(5 * 60)),
        Self::After(Duration::from_secs(15 * 60)),
        Self::After(Duration::from_secs(30 * 60)),
        Self::After(Duration::from_secs(45 * 60)),
        Self::After(Duration::from_secs(60 * 60)),
        Self::EndOfTrack,
    ];

    /// The menu row's text. Rounded **up** to whole minutes, so no preset can ever read
    /// "0 minutes" however short a duration is handed in from elsewhere.
    pub fn label(self) -> String {
        match self {
            Self::After(duration) => match duration.as_secs().div_ceil(60).max(1) {
                1 => "1 minute".to_string(),
                minutes => format!("{minutes} minutes"),
            },
            Self::EndOfTrack => "End of track".to_string(),
        }
    }
}
