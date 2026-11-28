use app_core::PlaybackStatus;
use mpris_server::{Metadata, Time, TrackId};

use crate::mpris::snapshot::MprisSnapshot;

/// The `org.mpris.MediaPlayer2.Player.Metadata` map for a snapshot.
pub(crate) fn metadata(snapshot: &MprisSnapshot) -> Metadata {
    let mut metadata = Metadata::new();
    metadata.set_trackid(Some(
        TrackId::try_from(snapshot.track_path.as_str()).unwrap_or(TrackId::NO_TRACK),
    ));
    metadata.set_title(snapshot.title.clone());
    if !snapshot.artists.is_empty() {
        metadata.set_artist(Some(snapshot.artists.clone()));
        metadata.set_album_artist(Some(snapshot.artists.clone()));
    }
    metadata.set_album(snapshot.album.clone());
    metadata.set_track_number(snapshot.track_number);
    metadata.set_length(
        snapshot
            .length
            .and_then(|length| i64::try_from(length.as_secs()).ok())
            .map(Time::from_secs),
    );
    metadata.set_art_url(snapshot.art_url.clone());
    metadata
}

/// Our playback status in MPRIS terms.
pub(crate) fn playback_status(status: PlaybackStatus) -> mpris_server::PlaybackStatus {
    match status {
        PlaybackStatus::Playing => mpris_server::PlaybackStatus::Playing,
        PlaybackStatus::Paused => mpris_server::PlaybackStatus::Paused,
        PlaybackStatus::Stopped => mpris_server::PlaybackStatus::Stopped,
    }
}

/// A position as MPRIS wants it: microseconds.
pub(crate) fn position(snapshot: &MprisSnapshot) -> Time {
    i64::try_from(snapshot.position.as_secs())
        .map(Time::from_secs)
        .unwrap_or(Time::ZERO)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mpris::art::NoArtUrls;
    use crate::mpris::track_path::NO_TRACK_PATH;
    use app_core::{PlayerState, TrackDuration};

    fn snapshot_with_a_track() -> MprisSnapshot {
        let state = PlayerState {
            queue: app_fakes::build_tracks(),
            queue_index: Some(0),
            position: TrackDuration::from_secs(7),
            ..PlayerState::default()
        };
        MprisSnapshot::from_state(&state, &NoArtUrls)
    }

    #[test]
    fn metadata_carries_the_mpris_keys_a_widget_reads() {
        let snapshot = snapshot_with_a_track();
        let metadata = metadata(&snapshot);

        assert_eq!(metadata.title(), snapshot.title.as_deref());
        assert_eq!(metadata.artist(), Some(snapshot.artists.clone()));
        assert_eq!(metadata.album(), snapshot.album.as_deref());
        assert_eq!(
            metadata.trackid().map(|id| id.to_string()),
            Some(snapshot.track_path.clone())
        );
        let length = snapshot.length.unwrap();
        assert_eq!(
            metadata.length(),
            Some(Time::from_secs(length.as_secs() as i64))
        );
    }

    #[test]
    fn an_empty_snapshot_still_carries_a_valid_no_track_id() {
        let metadata = metadata(&MprisSnapshot::default());
        assert_eq!(
            metadata.trackid().map(|id| id.to_string()),
            Some(NO_TRACK_PATH.to_string())
        );
        assert_eq!(metadata.title(), None);
        assert_eq!(metadata.length(), None);
        assert_eq!(metadata.art_url(), None);
    }

    #[test]
    fn art_url_is_set_only_when_the_snapshot_has_one() {
        let mut snapshot = snapshot_with_a_track();
        assert_eq!(metadata(&snapshot).art_url(), None);
        snapshot.art_url = Some("file:///tmp/cover.jpg".to_string());
        assert_eq!(
            metadata(&snapshot).art_url().as_deref(),
            Some("file:///tmp/cover.jpg")
        );
    }

    #[test]
    fn statuses_map_one_to_one() {
        assert_eq!(
            playback_status(PlaybackStatus::Playing),
            mpris_server::PlaybackStatus::Playing
        );
        assert_eq!(
            playback_status(PlaybackStatus::Paused),
            mpris_server::PlaybackStatus::Paused
        );
        assert_eq!(
            playback_status(PlaybackStatus::Stopped),
            mpris_server::PlaybackStatus::Stopped
        );
    }

    #[test]
    fn position_is_in_microseconds() {
        let snapshot = snapshot_with_a_track();
        assert_eq!(position(&snapshot).as_micros(), 7_000_000);
    }
}
