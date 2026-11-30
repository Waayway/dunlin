/// What happens when the queue runs out, 1:1 with [`app_core::RepeatMode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl From<app_core::RepeatMode> for RepeatMode {
    fn from(mode: app_core::RepeatMode) -> Self {
        match mode {
            app_core::RepeatMode::Off => Self::Off,
            app_core::RepeatMode::All => Self::All,
            app_core::RepeatMode::One => Self::One,
        }
    }
}

impl From<RepeatMode> for app_core::RepeatMode {
    fn from(mode: RepeatMode) -> Self {
        match mode {
            RepeatMode::Off => Self::Off,
            RepeatMode::All => Self::All,
            RepeatMode::One => Self::One,
        }
    }
}
