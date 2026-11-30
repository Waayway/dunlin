use app_core::ImageKind;

use super::{COVER, Quality};

/// One playable track.
///
/// `duration_ms` rather than a `Duration` and a `cover_url` rather than an image uuid:
/// every field is already in the shape a shell renders, so nothing downstream has to
/// know how TIDAL's resource CDN builds a URL.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist_id: String,
    pub artist_name: String,
    pub album_id: String,
    pub album_title: String,
    pub duration_ms: u64,
    pub quality: Quality,
    pub track_number: u32,
    pub disc_number: u32,
    pub popularity: u32,
    pub explicit: bool,
    /// TIDAL's own AI label. An *untagged* AI track cannot be detected (decision D4).
    pub ai: bool,
    /// When the user added it to the list it came from, in Unix seconds; `None` outside
    /// a playlist or the favorites.
    pub added_at_unix: Option<u64>,
    pub release_year: Option<u32>,
    pub cover_url: Option<String>,
}

impl From<app_core::Track> for Track {
    fn from(track: app_core::Track) -> Self {
        Self {
            id: track.id.as_str().to_string(),
            title: track.title,
            artist_id: track.artist_id.as_str().to_string(),
            artist_name: track.artist_name,
            album_id: track.album_id.as_str().to_string(),
            album_title: track.album_title,
            duration_ms: track.duration.as_secs() * 1_000,
            quality: track.quality.into(),
            track_number: track.track_number,
            disc_number: track.disc_number,
            popularity: track.meta.popularity,
            explicit: track.explicit,
            ai: track.ai,
            added_at_unix: track.meta.added_at,
            release_year: track.meta.release_year.map(u32::from),
            cover_url: track
                .cover
                .map(|cover| cover.url(COVER, ImageKind::Standard)),
        }
    }
}
