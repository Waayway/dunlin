use std::time::Duration;

use app_queue::SleepMode;

/// The sleep timer, with exactly the desktop's options (phase 7a).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SleepTimer {
    #[default]
    Off,
    After {
        minutes: u32,
    },
    EndOfTrack,
}

impl SleepTimer {
    /// The rows a menu offers, in the order the desktop shows them.
    pub const PRESETS: [Self; 7] = [
        Self::Off,
        Self::After { minutes: 5 },
        Self::After { minutes: 15 },
        Self::After { minutes: 30 },
        Self::After { minutes: 45 },
        Self::After { minutes: 60 },
        Self::EndOfTrack,
    ];

    /// The `app_queue` mode this arms, or `None` for [`Self::Off`] (which cancels).
    pub(crate) fn to_mode(self) -> Option<SleepMode> {
        match self {
            Self::Off => None,
            Self::After { minutes } => Some(SleepMode::After(Duration::from_secs(
                u64::from(minutes) * 60,
            ))),
            Self::EndOfTrack => Some(SleepMode::EndOfTrack),
        }
    }

    pub(crate) fn from_mode(mode: Option<SleepMode>) -> Self {
        match mode {
            None => Self::Off,
            // Rounded up, the same way `SleepMode::label` does, so a timer armed with a
            // sub-minute duration never reads back as "0 minutes".
            Some(SleepMode::After(duration)) => Self::After {
                minutes: duration.as_secs().div_ceil(60).max(1) as u32,
            },
            Some(SleepMode::EndOfTrack) => Self::EndOfTrack,
        }
    }
}
