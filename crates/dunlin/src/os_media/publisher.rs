use app_core::PlayerState;
use integrations::ArtUrlSource;
use integrations::mpris::MprisSnapshot;

use super::OsMediaControls;
use super::diff::{metadata_differs, playback_differs};
use super::metadata::{now_playing_from, playback_from};

/// Turns a stream of `PlayerState`s into the fewest possible calls into
/// [`OsMediaControls`]: metadata and playback are only republished when they actually
/// change, not on every position tick — macOS extrapolates the Now Playing elapsed time
/// from the rate and the last position it was told, same as any MPRIS client already
/// does on Linux.
pub(crate) struct Publisher {
    last: Option<MprisSnapshot>,
}

impl Publisher {
    pub(crate) fn new() -> Self {
        Self { last: None }
    }

    pub(crate) fn publish(
        &mut self,
        controls: &mut dyn OsMediaControls,
        state: &PlayerState,
        art: &dyn ArtUrlSource,
    ) {
        let next = MprisSnapshot::from_state(state, art);
        let changed = |differs: fn(&MprisSnapshot, &MprisSnapshot) -> bool| {
            self.last.as_ref().is_none_or(|last| differs(last, &next))
        };
        if changed(metadata_differs) {
            controls.set_now_playing(now_playing_from(&next));
        }
        if changed(playback_differs) {
            controls.set_playback(playback_from(&next));
        }
        self.last = Some(next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::os_media::FakeOsMediaControls;
    use app_core::{PlaybackStatus, TrackDuration};
    use integrations::NoArtUrls;

    fn state_at(index: usize, status: PlaybackStatus, position: u64) -> PlayerState {
        PlayerState {
            queue: app_fakes::build_tracks(),
            queue_index: Some(index),
            status,
            position: TrackDuration::from_secs(position),
            ..PlayerState::default()
        }
    }

    #[test]
    fn the_first_publish_always_sends_both_even_with_nothing_loaded() {
        let mut publisher = Publisher::new();
        let mut controls = FakeOsMediaControls::default();
        publisher.publish(&mut controls, &PlayerState::default(), &NoArtUrls);
        assert_eq!(controls.now_playing_calls.len(), 1);
        assert_eq!(controls.now_playing_calls[0], None);
        assert_eq!(controls.playback_calls.len(), 1);
        assert_eq!(controls.playback_calls[0].status, PlaybackStatus::Stopped);
    }

    #[test]
    fn ordinary_ticks_publish_nothing_more() {
        let mut publisher = Publisher::new();
        let mut controls = FakeOsMediaControls::default();
        publisher.publish(
            &mut controls,
            &state_at(0, PlaybackStatus::Playing, 10),
            &NoArtUrls,
        );
        publisher.publish(
            &mut controls,
            &state_at(0, PlaybackStatus::Playing, 11),
            &NoArtUrls,
        );
        publisher.publish(
            &mut controls,
            &state_at(0, PlaybackStatus::Playing, 12),
            &NoArtUrls,
        );
        assert_eq!(controls.now_playing_calls.len(), 1);
        assert_eq!(controls.playback_calls.len(), 1);
    }

    #[test]
    fn pausing_republishes_playback_only() {
        let mut publisher = Publisher::new();
        let mut controls = FakeOsMediaControls::default();
        publisher.publish(
            &mut controls,
            &state_at(0, PlaybackStatus::Playing, 10),
            &NoArtUrls,
        );
        publisher.publish(
            &mut controls,
            &state_at(0, PlaybackStatus::Paused, 10),
            &NoArtUrls,
        );
        assert_eq!(controls.now_playing_calls.len(), 1);
        assert_eq!(controls.playback_calls.len(), 2);
        assert_eq!(controls.playback_calls[1].status, PlaybackStatus::Paused);
    }

    #[test]
    fn a_seek_republishes_playback_only() {
        let mut publisher = Publisher::new();
        let mut controls = FakeOsMediaControls::default();
        publisher.publish(
            &mut controls,
            &state_at(0, PlaybackStatus::Playing, 10),
            &NoArtUrls,
        );
        publisher.publish(
            &mut controls,
            &state_at(0, PlaybackStatus::Playing, 90),
            &NoArtUrls,
        );
        assert_eq!(controls.now_playing_calls.len(), 1);
        assert_eq!(controls.playback_calls.len(), 2);
    }

    #[test]
    fn a_track_change_republishes_both() {
        let mut publisher = Publisher::new();
        let mut controls = FakeOsMediaControls::default();
        publisher.publish(
            &mut controls,
            &state_at(0, PlaybackStatus::Playing, 10),
            &NoArtUrls,
        );
        publisher.publish(
            &mut controls,
            &state_at(1, PlaybackStatus::Playing, 0),
            &NoArtUrls,
        );
        assert_eq!(controls.now_playing_calls.len(), 2);
        assert_eq!(controls.playback_calls.len(), 2);
    }

    #[test]
    fn the_queue_ending_clears_now_playing_exactly_once() {
        let mut publisher = Publisher::new();
        let mut controls = FakeOsMediaControls::default();
        publisher.publish(
            &mut controls,
            &state_at(0, PlaybackStatus::Playing, 10),
            &NoArtUrls,
        );
        publisher.publish(&mut controls, &PlayerState::default(), &NoArtUrls);
        publisher.publish(&mut controls, &PlayerState::default(), &NoArtUrls);
        assert_eq!(controls.now_playing_calls.len(), 2);
        assert_eq!(controls.now_playing_calls[1], None);
        assert_eq!(controls.playback_calls.len(), 2);
        assert_eq!(controls.playback_calls[1].status, PlaybackStatus::Stopped);
    }
}
