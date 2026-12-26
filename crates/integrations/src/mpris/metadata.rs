use app_core::{PlaybackStatus, RepeatMode};
use mpris_server::{LoopStatus, Metadata, Time, TrackId};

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

/// Our repeat mode in MPRIS terms.
pub(crate) fn loop_status(repeat: RepeatMode) -> LoopStatus {
    match repeat {
        RepeatMode::Off => LoopStatus::None,
        RepeatMode::All => LoopStatus::Playlist,
        RepeatMode::One => LoopStatus::Track,
    }
}

/// The inverse of [`loop_status`], for `SetLoopStatus`: the mapping is 1:1, so there is
/// no judgment call to make at the point where the command is planned.
pub(crate) fn repeat_mode(loop_status: LoopStatus) -> RepeatMode {
    match loop_status {
        LoopStatus::None => RepeatMode::Off,
        LoopStatus::Playlist => RepeatMode::All,
        LoopStatus::Track => RepeatMode::One,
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
    use crate::art::NoArtUrls;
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

    #[test]
    fn loop_status_round_trips_through_repeat_mode() {
        for repeat in [RepeatMode::Off, RepeatMode::All, RepeatMode::One] {
            assert_eq!(repeat_mode(loop_status(repeat)), repeat);
        }
    }

    #[test]
    fn loop_status_maps_onto_the_spec_names() {
        assert_eq!(loop_status(RepeatMode::Off), LoopStatus::None);
        assert_eq!(loop_status(RepeatMode::All), LoopStatus::Playlist);
        assert_eq!(loop_status(RepeatMode::One), LoopStatus::Track);
    }
}
