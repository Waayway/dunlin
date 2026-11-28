use std::time::{SystemTime, UNIX_EPOCH};

use app_core::{Track, TrackDuration};
use serde::{Deserialize, Serialize};

/// What every scrobbling service needs to know about a track. Service-specific shapes
/// (ListenBrainz' `track_metadata`, Last.fm's form fields) are built from this.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListenInfo {
    /// The TIDAL track id, passed along as extra info so a service can de-duplicate.
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub track_number: u32,
    /// Track length in seconds; 0 when unknown.
    pub duration_secs: u64,
}

impl ListenInfo {
    pub fn from_track(track: &Track) -> Self {
        Self {
            track_id: track.id.to_string(),
            title: track.title.clone(),
            artist: track.artist_name.clone(),
            album: track.album_title.clone(),
            track_number: track.track_number,
            duration_secs: track.duration.as_secs(),
        }
    }

    pub fn duration(&self) -> TrackDuration {
        TrackDuration::from_secs(self.duration_secs)
    }
}

/// A listen that happened: the track, plus when playback of it started (Unix seconds,
/// which is the timestamp both ListenBrainz and Last.fm want).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listen {
    pub info: ListenInfo,
    pub started_at: u64,
}

impl Listen {
    pub fn new(info: ListenInfo, started_at: u64) -> Self {
        Self { info, started_at }
    }
}

/// Unix seconds for a `SystemTime`. A clock before 1970 (or a clock that jumped) yields 0
/// rather than a panic; a service may reject that listen, which the queue then drops.
pub fn unix_secs(now: SystemTime) -> u64 {
    now.duration_since(UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_listen_info_copies_what_a_service_needs() {
        let track = app_fakes::build_tracks().swap_remove(0);
        let info = ListenInfo::from_track(&track);
        assert_eq!(info.title, track.title);
        assert_eq!(info.artist, track.artist_name);
        assert_eq!(info.album, track.album_title);
        assert_eq!(info.track_id, track.id.to_string());
        assert_eq!(info.duration(), track.duration);
    }

    #[test]
    fn a_listen_round_trips_through_json() {
        let info = ListenInfo::from_track(&app_fakes::build_tracks().swap_remove(0));
        let listen = Listen::new(info, 1_700_000_000);
        let text = serde_json::to_string(&listen).unwrap();
        assert_eq!(serde_json::from_str::<Listen>(&text).unwrap(), listen);
    }

    #[test]
    fn unix_seconds_count_from_the_epoch() {
        assert_eq!(unix_secs(UNIX_EPOCH), 0);
        assert_eq!(
            unix_secs(UNIX_EPOCH + Duration::from_secs(1_700_000_000)),
            1_700_000_000
        );
    }

    #[test]
    fn a_clock_before_the_epoch_yields_zero_instead_of_panicking() {
        assert_eq!(unix_secs(UNIX_EPOCH - Duration::from_secs(10)), 0);
    }
}
