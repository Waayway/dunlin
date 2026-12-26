use mpris_server::{Property, Time};

use crate::mpris::metadata::{loop_status, metadata, playback_status, position};
use crate::mpris::snapshot::MprisSnapshot;

/// A position change larger than this, without a track change, is a seek rather than
/// playback progressing (snapshots arrive about once a second while playing). Scaled by
/// the playback rate, since the position is track time: at 2x, a second of wall clock
/// moves it two seconds, which is ordinary progress rather than a jump.
const SEEK_THRESHOLD_SECS: u64 = 2;

/// The `PropertiesChanged` payload between two snapshots: only what actually changed, so
/// that widgets are not woken once a second for nothing.
///
/// `Position` is deliberately absent — the spec forbids it as a property change and wants
/// the `Seeked` signal instead (see `seeked`).
pub(crate) fn changed_properties(old: &MprisSnapshot, new: &MprisSnapshot) -> Vec<Property> {
    let mut changed = Vec::new();
    if old.status != new.status {
        changed.push(Property::PlaybackStatus(playback_status(new.status)));
    }
    if metadata_differs(old, new) {
        changed.push(Property::Metadata(metadata(new)));
    }
    if old.volume != new.volume {
        changed.push(Property::Volume(new.volume));
    }
    if old.rate != new.rate {
        changed.push(Property::Rate(new.rate));
    }
    if old.shuffle != new.shuffle {
        changed.push(Property::Shuffle(new.shuffle.is_on()));
    }
    if old.repeat != new.repeat {
        changed.push(Property::LoopStatus(loop_status(new.repeat)));
    }
    if old.can_go_next != new.can_go_next {
        changed.push(Property::CanGoNext(new.can_go_next));
    }
    if old.can_go_previous != new.can_go_previous {
        changed.push(Property::CanGoPrevious(new.can_go_previous));
    }
    if old.can_play != new.can_play {
        changed.push(Property::CanPlay(new.can_play));
    }
    if old.can_pause != new.can_pause {
        changed.push(Property::CanPause(new.can_pause));
    }
    if old.can_seek != new.can_seek {
        changed.push(Property::CanSeek(new.can_seek));
    }
    changed
}

/// The position to announce with a `Seeked` signal, if the position moved in a way a
/// client cannot predict: backwards, or forwards by more than playback could have
/// advanced. A track change is not a seek.
pub(crate) fn seeked(old: &MprisSnapshot, new: &MprisSnapshot) -> Option<Time> {
    if old.track_path != new.track_path {
        return None;
    }
    let (from, to) = (old.position.as_secs(), new.position.as_secs());
    let threshold = (SEEK_THRESHOLD_SECS as f64 * new.rate.max(1.0)) as u64;
    let jumped = to < from || to.saturating_sub(from) > threshold;
    jumped.then(|| position(new))
}

fn metadata_differs(old: &MprisSnapshot, new: &MprisSnapshot) -> bool {
    old.track_path != new.track_path
        || old.title != new.title
        || old.artists != new.artists
        || old.album != new.album
        || old.track_number != new.track_number
        || old.length != new.length
        || old.art_url != new.art_url
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::NoArtUrls;
    use app_core::{PlaybackStatus, PlayerState, TrackDuration};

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
    fn an_unchanged_snapshot_changes_nothing() {
        let snapshot = snapshot_at(1, 10);
        assert!(changed_properties(&snapshot, &snapshot).is_empty());
    }

    #[test]
    fn playback_progress_alone_changes_nothing() {
        let before = snapshot_at(1, 10);
        let after = snapshot_at(1, 11);
        assert!(changed_properties(&before, &after).is_empty());
    }

    #[test]
    fn a_status_change_is_announced() {
        let before = snapshot_at(1, 10);
        let mut after = before.clone();
        after.status = PlaybackStatus::Paused;
        assert_eq!(
            changed_properties(&before, &after),
            vec![Property::PlaybackStatus(
                mpris_server::PlaybackStatus::Paused
            )]
        );
    }

    #[test]
    fn a_track_change_in_the_middle_of_the_queue_announces_metadata_only() {
        let before = snapshot_at(1, 0);
        let after = snapshot_at(2, 0);
        let changed = changed_properties(&before, &after);
        assert_eq!(changed.len(), 1);
        assert!(matches!(changed[0], Property::Metadata(_)));
    }

    #[test]
    fn leaving_the_first_track_also_announces_can_go_previous() {
        let changed = changed_properties(&snapshot_at(0, 0), &snapshot_at(1, 0));
        assert_eq!(
            changed
                .iter()
                .filter(|property| matches!(property, Property::Metadata(_)))
                .count(),
            1
        );
        assert!(changed.contains(&Property::CanGoPrevious(true)));
    }

    #[test]
    fn a_volume_change_is_announced() {
        let before = snapshot_at(1, 10);
        let mut after = before.clone();
        after.volume = 0.5;
        assert_eq!(
            changed_properties(&before, &after),
            vec![Property::Volume(0.5)]
        );
    }

    /// A speed change is announced, so a client's own progress bar re-extrapolates from
    /// the new rate instead of drifting.
    #[test]
    fn a_rate_change_is_announced() {
        let before = snapshot_at(1, 10);
        let mut after = before.clone();
        after.rate = 2.0;
        assert_eq!(
            changed_properties(&before, &after),
            vec![Property::Rate(2.0)]
        );
    }

    /// A widget's shuffle toggle and repeat cycle both need to see the change — this is
    /// the round-trip F-6 is about: before this, the properties were never carried at
    /// all, so a widget could never learn the player was shuffling or repeating.
    #[test]
    fn a_shuffle_change_is_announced() {
        let before = snapshot_at(1, 10);
        let mut after = before.clone();
        after.shuffle = app_core::ShuffleMode::Tracks;
        assert_eq!(
            changed_properties(&before, &after),
            vec![Property::Shuffle(true)]
        );
    }

    #[test]
    fn a_repeat_change_is_announced_as_the_matching_loop_status() {
        let before = snapshot_at(1, 10);
        let mut after = before.clone();
        after.repeat = app_core::RepeatMode::One;
        assert_eq!(
            changed_properties(&before, &after),
            vec![Property::LoopStatus(mpris_server::LoopStatus::Track)]
        );
    }

    /// At 2x the position advances two seconds per snapshot, which is progress rather
    /// than a seek: without the rate in the threshold every tick would fire a spurious
    /// `Seeked`.
    #[test]
    fn progress_at_double_speed_is_not_mistaken_for_a_seek() {
        let mut before = snapshot_at(1, 10);
        let mut after = snapshot_at(1, 13);
        before.rate = 2.0;
        after.rate = 2.0;
        assert_eq!(seeked(&before, &after), None);

        // A real jump at 2x is still a jump.
        let mut jumped = snapshot_at(1, 90);
        jumped.rate = 2.0;
        assert_eq!(seeked(&before, &jumped), Some(Time::from_secs(90)));
    }

    #[test]
    fn reaching_the_end_of_the_queue_announces_the_can_go_flags() {
        let tracks = app_fakes::build_tracks();
        let before = snapshot_at(0, 0);
        let after = snapshot_at(tracks.len() - 1, 0);
        let changed = changed_properties(&before, &after);
        assert!(changed.contains(&Property::CanGoNext(false)));
        assert!(changed.contains(&Property::CanGoPrevious(true)));
    }

    #[test]
    fn stopping_announces_status_metadata_and_every_can_flag() {
        let before = snapshot_at(1, 10);
        let after = MprisSnapshot::from_state(&PlayerState::default(), &NoArtUrls);
        let changed = changed_properties(&before, &after);
        assert!(changed.contains(&Property::PlaybackStatus(
            mpris_server::PlaybackStatus::Stopped
        )));
        assert!(changed.contains(&Property::CanPlay(false)));
        assert!(changed.contains(&Property::CanPause(false)));
        assert!(changed.contains(&Property::CanSeek(false)));
    }

    #[test]
    fn a_small_forward_step_is_not_a_seek() {
        assert_eq!(seeked(&snapshot_at(1, 10), &snapshot_at(1, 11)), None);
    }

    #[test]
    fn a_jump_forward_is_a_seek() {
        assert_eq!(
            seeked(&snapshot_at(1, 10), &snapshot_at(1, 90)),
            Some(Time::from_secs(90))
        );
    }

    #[test]
    fn a_jump_backwards_is_a_seek() {
        assert_eq!(
            seeked(&snapshot_at(1, 90), &snapshot_at(1, 10)),
            Some(Time::from_secs(10))
        );
    }

    #[test]
    fn a_track_change_is_not_a_seek() {
        assert_eq!(seeked(&snapshot_at(0, 200), &snapshot_at(1, 0)), None);
    }
}
