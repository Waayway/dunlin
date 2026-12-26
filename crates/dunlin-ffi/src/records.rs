//! The facade's records, restated for the generator — see `enums.rs` for why
//! `#[uniffi::remote]` and not a second set of types.

use dunlin_core::dto::{
    Album, AlbumDetail, Artist, ArtistDetail, AudioCacheSettings, AudioCacheUsage, EqPoint,
    EqualizerSettings, HistoryEntry, HomeFeed, LibraryPage, Lyrics, LyricsLine, NetworkStats,
    OutputInfo, OutputProfile, PlayerSnapshot, Playlist, PlaylistDetail, QueueItem, SearchResults,
    Shelf, Track,
};

#[uniffi::remote(Record)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist_id: String,
    pub artist_name: String,
    pub album_id: String,
    pub album_title: String,
    pub duration_ms: u64,
    pub quality: dunlin_core::dto::Quality,
    pub track_number: u32,
    pub disc_number: u32,
    pub popularity: u32,
    pub explicit: bool,
    pub ai: bool,
    pub added_at_unix: Option<u64>,
    pub release_year: Option<u32>,
    pub cover_url: Option<String>,
}

#[uniffi::remote(Record)]
pub struct Album {
    pub id: String,
    pub title: String,
    pub artist_id: String,
    pub artist_name: String,
    pub release_year: Option<u32>,
    pub track_count: u32,
    pub quality: dunlin_core::dto::Quality,
    pub explicit: bool,
    pub ai: bool,
    pub cover_url: Option<String>,
}

#[uniffi::remote(Record)]
pub struct AlbumDetail {
    pub album: Album,
    pub tracks: Vec<Track>,
}

#[uniffi::remote(Record)]
pub struct Artist {
    pub id: String,
    pub name: String,
    pub picture_url: Option<String>,
}

#[uniffi::remote(Record)]
pub struct ArtistDetail {
    pub artist: Artist,
    pub top_tracks: Vec<Track>,
    pub albums: Vec<Album>,
}

#[uniffi::remote(Record)]
pub struct Playlist {
    pub id: String,
    pub title: String,
    pub creator_name: Option<String>,
    pub track_count: u32,
    pub description: Option<String>,
    pub cover_url: Option<String>,
}

#[uniffi::remote(Record)]
pub struct PlaylistDetail {
    pub playlist: Playlist,
    pub tracks: Vec<Track>,
}

#[uniffi::remote(Record)]
pub struct SearchResults {
    pub query: String,
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
}

#[uniffi::remote(Record)]
pub struct LibraryPage {
    pub favorite_tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
    pub playlists: Vec<Playlist>,
}

#[uniffi::remote(Record)]
pub struct Shelf {
    pub id: String,
    pub title: String,
    pub items: Vec<dunlin_core::dto::HomeItem>,
    pub is_recommendation: bool,
}

#[uniffi::remote(Record)]
pub struct HomeFeed {
    pub shelves: Vec<Shelf>,
}

#[uniffi::remote(Record)]
pub struct HistoryEntry {
    pub id: i64,
    pub track: Track,
    pub played_at_unix: u64,
    pub listened_secs: u64,
}

#[uniffi::remote(Record)]
pub struct LyricsLine {
    pub at_ms: Option<u64>,
    pub text: String,
}

#[uniffi::remote(Record)]
pub struct Lyrics {
    pub track_id: String,
    pub lines: Vec<LyricsLine>,
    pub synced: bool,
    pub provider: Option<String>,
}

#[uniffi::remote(Record)]
pub struct QueueItem {
    pub entry_id: String,
    pub track: Track,
    pub origin: dunlin_core::dto::QueueOrigin,
}

#[uniffi::remote(Record)]
pub struct EqPoint {
    pub kind: dunlin_core::dto::BandKind,
    pub frequency_hz: f32,
    pub gain_db: f32,
    pub q: f32,
    pub enabled: bool,
}

#[uniffi::remote(Record)]
pub struct EqualizerSettings {
    pub preset: dunlin_core::dto::EqPreset,
    pub custom_points: Vec<EqPoint>,
    pub preamp_db: f32,
    pub auto_headroom: bool,
}

#[uniffi::remote(Record)]
pub struct OutputInfo {
    pub key: String,
    pub label: String,
    pub kind: dunlin_core::dto::OutputKind,
}

#[uniffi::remote(Record)]
pub struct OutputProfile {
    pub key: String,
    pub label: String,
    pub kind: dunlin_core::dto::OutputKind,
    pub settings: EqualizerSettings,
}

#[uniffi::remote(Record)]
pub struct PlayerSnapshot {
    pub status: dunlin_core::dto::PlaybackStatus,
    pub current: Option<Track>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub shuffle: dunlin_core::dto::ShuffleMode,
    pub repeat: dunlin_core::dto::RepeatMode,
    pub speed: f32,
    pub volume_position: f32,
    pub sleep_timer: dunlin_core::dto::SleepTimer,
    pub sleep_remaining_secs: Option<u64>,
    pub user_queue: Vec<QueueItem>,
    pub context_queue: Vec<QueueItem>,
    pub context_label: String,
    pub error: Option<String>,
}

#[uniffi::remote(Record)]
pub struct NetworkStats {
    pub stalls: u64,
    pub waited_ms: u64,
}

/// D17/phase 22b.
#[uniffi::remote(Record)]
pub struct AudioCacheSettings {
    pub enabled: bool,
    pub limit: dunlin_core::dto::AudioCacheLimit,
}

/// D17/phase 22b.
#[uniffi::remote(Record)]
pub struct AudioCacheUsage {
    pub usage_bytes: u64,
    pub entry_count: u64,
    pub hits: u64,
    pub misses: u64,
}
