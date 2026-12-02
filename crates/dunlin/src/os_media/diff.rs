use integrations::mpris::MprisSnapshot;

/// A position change larger than this, without a track change, is a seek rather than
/// playback progressing — snapshots arrive about once a second while playing. Mirrors
/// `integrations::mpris::diff`'s own threshold and reasoning (that module is behind the
/// `mpris` cfg and returns `zbus`/`mpris_server` types, so it is not reachable from a
/// crate macOS and Windows also build): scaled by the rate, since position is track time.
const SEEK_THRESHOLD_SECS: u64 = 2;

/// Whether `Publisher` should call [`super::OsMediaControls::set_now_playing`] again.
pub(crate) fn metadata_differs(old: &MprisSnapshot, new: &MprisSnapshot) -> bool {
    old.track_path != new.track_path
        || old.title != new.title
        || old.artists != new.artists
        || old.album != new.album
        || old.length != new.length
        || old.art_url != new.art_url
}

/// Whether `Publisher` should call [`super::OsMediaControls::set_playback`] again: the
/// status changed, the track changed, or the position jumped in a way the OS could not
/// have extrapolated itself (a seek, forward or backward).
pub(crate) fn playback_differs(old: &MprisSnapshot, new: &MprisSnapshot) -> bool {
    if old.status != new.status || old.track_path != new.track_path {
        return true;
    }
    let (from, to) = (old.position.as_secs(), new.position.as_secs());
    let threshold = (SEEK_THRESHOLD_SECS as f64 * new.rate.max(1.0)) as u64;
    to < from || to.saturating_sub(from) > threshold
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::{PlaybackStatus, PlayerState, TrackDuration};
    use integrations::NoArtUrls;

    fn snapshot_at(index: usize, position: u64) -> MprisSnapshot {
        let state = PlayerState {
            queue: app_fakes::build_tracks(),
            queue_index: Some(index),
            status: PlaybackStatus::Playing,
            position: TrackDuration::from_secs(position),
            ..PlayerState::default()
        };
        MprisSnapshot::from_state(&state, &NoArtUrls)
    }

    #[test]
    fn ordinary_progress_changes_neither() {
        let before = snapshot_at(0, 10);
        let after = snapshot_at(0, 11);
        assert!(!metadata_differs(&before, &after));
        assert!(!playback_differs(&before, &after));
    }

    #[test]
    fn a_status_change_is_a_playback_change_only() {
        let before = snapshot_at(0, 10);
        let mut after = before.clone();
        after.status = PlaybackStatus::Paused;
        assert!(!metadata_differs(&before, &after));
        assert!(playback_differs(&before, &after));
    }

    #[test]
    fn a_track_change_is_both() {
        let before = snapshot_at(0, 10);
        let after = snapshot_at(1, 0);
        assert!(metadata_differs(&before, &after));
        assert!(playback_differs(&before, &after));
    }

    #[test]
    fn a_big_forward_jump_is_a_seek() {
        assert!(playback_differs(&snapshot_at(0, 10), &snapshot_at(0, 90)));
    }

    #[test]
    fn a_backward_jump_is_a_seek() {
        assert!(playback_differs(&snapshot_at(0, 90), &snapshot_at(0, 10)));
    }

    #[test]
    fn fast_forward_progress_at_double_speed_is_not_mistaken_for_a_seek() {
        let mut before = snapshot_at(0, 10);
        let mut after = snapshot_at(0, 13);
        before.rate = 2.0;
        after.rate = 2.0;
        assert!(!playback_differs(&before, &after));
    }
}
