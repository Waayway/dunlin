//! The records and enums the facade speaks: plain Rust values with `String` ids, `u64`
//! milliseconds and ready-made cover URLs, so they cross an FFI boundary unchanged.
//!
//! Each file holds one type and the conversion from its `app_core` counterpart, which is
//! the only place the two shapes are allowed to know about each other.

mod album;
mod artist;
mod audio_cache;
mod buffer_ahead;
mod eq_edit_target;
mod equalizer;
mod history_entry;
mod home;
mod library_page;
mod login_status;
mod lyrics;
mod network_stats;
mod output;
mod play_source;
mod playlist;
mod quality;
mod queue_item;
mod queue_origin;
mod repeat_mode;
mod search_results;
mod shuffle_mode;
mod sleep_timer;
mod snapshot;
mod track;

pub use album::{Album, AlbumDetail};
pub use artist::{Artist, ArtistDetail};
pub use audio_cache::{AudioCacheLimit, AudioCacheSettings, AudioCacheUsage};
pub use buffer_ahead::BufferAhead;
pub use eq_edit_target::EqEditTarget;
pub use equalizer::{BandKind, EqPoint, EqPreset, EqualizerSettings};
pub use history_entry::HistoryEntry;
pub use home::{HomeFeed, HomeItem, Shelf};
pub use library_page::LibraryPage;
pub use login_status::LoginStatus;
pub use lyrics::{Lyrics, LyricsLine};
pub use network_stats::NetworkStats;
pub use output::{OutputInfo, OutputKind, OutputProfile};
pub use play_source::PlaySource;
pub use playlist::{Playlist, PlaylistDetail};
pub use quality::Quality;
pub use queue_item::{QueueItem, QueueSlot};
pub use queue_origin::QueueOrigin;
pub use repeat_mode::RepeatMode;
pub use search_results::SearchResults;
pub use shuffle_mode::ShuffleMode;
pub use sleep_timer::SleepTimer;
pub use snapshot::{PlaybackStatus, PlayerSnapshot};
pub use track::Track;

/// The cover size every record carries a URL for: 640 px square, which is large enough
/// for a phone's Now Playing art and small enough for a grid.
pub(crate) const COVER: app_core::ImageSize = app_core::ImageSize::W640;
