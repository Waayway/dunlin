//! The facade's enums, restated for the generator. `#[uniffi::remote]` exports a type
//! another crate owns: the shape is declared here, the type itself stays
//! [`dunlin_core::dto`]'s, so there is no conversion and nothing to keep in step beyond
//! this file.

use dunlin_core::dto::{
    AudioCacheLimit, BandKind, BufferAhead, EqEditTarget, EqPreset, HomeItem, LoginStatus,
    OutputKind, PlaySource, PlaybackStatus, Quality, QueueOrigin, RepeatMode, ShuffleMode,
    SleepTimer,
};

#[uniffi::remote(Enum)]
pub enum BufferAhead {
    Standard,
    Long,
}

/// D17/phase 22b.
#[uniffi::remote(Enum)]
pub enum AudioCacheLimit {
    OneGb,
    FiveGb,
    TenGb,
    TwentyGb,
}

#[uniffi::remote(Enum)]
pub enum Quality {
    Normal,
    High,
    Lossless,
    HiRes,
}

#[uniffi::remote(Enum)]
pub enum ShuffleMode {
    Off,
    Tracks,
    AlbumRuns,
    ArtistRuns,
}

#[uniffi::remote(Enum)]
pub enum RepeatMode {
    Off,
    All,
    One,
}

#[uniffi::remote(Enum)]
pub enum PlaybackStatus {
    Idle,
    Playing,
    Paused,
    Buffering,
}

#[uniffi::remote(Enum)]
pub enum SleepTimer {
    Off,
    After { minutes: u32 },
    EndOfTrack,
}

#[uniffi::remote(Enum)]
pub enum LoginStatus {
    LoggedOut,
    AwaitingBrowser { url: String },
    AwaitingDeviceCode { url: String, user_code: String },
    LoggedIn { user: String },
    Failed { reason: String },
}

#[uniffi::remote(Enum)]
pub enum PlaySource {
    SingleTrack {
        id: String,
    },
    Album {
        id: String,
        start_at: Option<String>,
    },
    Playlist {
        id: String,
        start_at: Option<String>,
    },
    ArtistTopTracks {
        id: String,
        start_at: Option<String>,
    },
    Tracks {
        ids: Vec<String>,
        label: String,
        start_at: Option<String>,
    },
}

#[uniffi::remote(Enum)]
pub enum BandKind {
    Peak,
    LowShelf,
    HighShelf,
    LowPass,
    HighPass,
}

#[uniffi::remote(Enum)]
pub enum EqPreset {
    Flat,
    Bass,
    Vocal,
    Acoustic,
    Rock,
    Classical,
    Custom,
}

#[uniffi::remote(Enum)]
pub enum OutputKind {
    Speaker,
    Wired,
    Bluetooth,
    Usb,
    Car,
    Other,
}

#[uniffi::remote(Enum)]
pub enum EqEditTarget {
    Default,
    Output { key: String },
}

/// Phase 25/D18, F-17: where one queue entry came from.
#[uniffi::remote(Enum)]
pub enum QueueOrigin {
    Context,
    User,
    Autoplay,
}

#[uniffi::remote(Enum)]
pub enum HomeItem {
    Album {
        album: dunlin_core::dto::Album,
    },
    Playlist {
        playlist: dunlin_core::dto::Playlist,
    },
    Artist {
        artist: dunlin_core::dto::Artist,
    },
}
