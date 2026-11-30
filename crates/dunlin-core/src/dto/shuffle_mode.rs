/// How the pending context queue is ordered, 1:1 with [`app_core::ShuffleMode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShuffleMode {
    #[default]
    Off,
    /// Smart shuffle, one track at a time.
    Tracks,
    AlbumRuns,
    ArtistRuns,
}

impl From<app_core::ShuffleMode> for ShuffleMode {
    fn from(mode: app_core::ShuffleMode) -> Self {
        match mode {
            app_core::ShuffleMode::Off => Self::Off,
            app_core::ShuffleMode::Tracks => Self::Tracks,
            app_core::ShuffleMode::AlbumRuns => Self::AlbumRuns,
            app_core::ShuffleMode::ArtistRuns => Self::ArtistRuns,
        }
    }
}

impl From<ShuffleMode> for app_core::ShuffleMode {
    fn from(mode: ShuffleMode) -> Self {
        match mode {
            ShuffleMode::Off => Self::Off,
            ShuffleMode::Tracks => Self::Tracks,
            ShuffleMode::AlbumRuns => Self::AlbumRuns,
            ShuffleMode::ArtistRuns => Self::ArtistRuns,
        }
    }
}
