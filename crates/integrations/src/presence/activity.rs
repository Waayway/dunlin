use std::time::SystemTime;

use app_core::{PlaybackStatus, PlayerState};

use crate::presence::config::{PresenceConfig, TimestampMode};
use crate::scrobble::unix_secs;

/// The time bar Discord should show, in Unix seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Timestamps {
    pub start: Option<u64>,
    pub end: Option<u64>,
}

impl Timestamps {
    pub fn is_empty(&self) -> bool {
        self.start.is_none() && self.end.is_none()
    }
}

/// What Discord should display, as plain data: `details` is the track, `state` the artist,
/// `large_text` the album, in the places Discord shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresenceActivity {
    pub details: String,
    pub state: String,
    pub large_text: String,
    pub large_image: String,
    pub timestamps: Timestamps,
}

/// Either show this, or show nothing at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresenceUpdate {
    Clear,
    Set(PresenceActivity),
}

/// Maps the player state to what presence should show.
///
/// Only playing counts: paused or stopped clears the presence, because a frozen "listening
/// to" line for hours is worse than none. The time bar is derived from the position, so
/// Discord animates it without further updates.
pub fn activity(state: &PlayerState, config: &PresenceConfig, now: SystemTime) -> PresenceUpdate {
    if state.status != PlaybackStatus::Playing {
        return PresenceUpdate::Clear;
    }
    let Some(track) = state.current_track() else {
        return PresenceUpdate::Clear;
    };
    let position = state.position.as_secs();
    let length = track.duration.as_secs();
    let seconds = unix_secs(now);
    let timestamps = match config.timestamps {
        TimestampMode::Off => Timestamps::default(),
        TimestampMode::Elapsed => Timestamps {
            start: Some(seconds.saturating_sub(position)),
            end: None,
        },
        TimestampMode::Remaining => Timestamps {
            start: None,
            end: Some(seconds.saturating_add(length.saturating_sub(position))),
        },
    };
    PresenceUpdate::Set(PresenceActivity {
        details: track.title.clone(),
        state: track.artist_name.clone(),
        large_text: track.album_title.clone(),
        large_image: config.large_image.clone(),
        timestamps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::{Track, TrackDuration};
    use std::time::{Duration, UNIX_EPOCH};

    const NOW: u64 = 1_700_000_000;

    fn now() -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(NOW)
    }

    fn tracks() -> Vec<Track> {
        let mut tracks = app_fakes::build_tracks();
        tracks.truncate(1);
        tracks[0].duration = TrackDuration::from_secs(200);
        tracks
    }

    fn state(status: PlaybackStatus, position: u64) -> PlayerState {
        PlayerState {
            queue: tracks(),
            queue_index: Some(0),
            status,
            position: TrackDuration::from_secs(position),
            ..PlayerState::default()
        }
    }

    fn config(timestamps: TimestampMode) -> PresenceConfig {
        PresenceConfig {
            enabled: true,
            timestamps,
            ..PresenceConfig::default()
        }
    }

    fn set(update: PresenceUpdate) -> PresenceActivity {
        match update {
            PresenceUpdate::Set(activity) => activity,
            PresenceUpdate::Clear => panic!("expected an activity, got Clear"),
        }
    }

    #[test]
    fn playing_shows_the_track_the_artist_and_the_album() {
        let tracks = tracks();
        let activity = set(activity(
            &state(PlaybackStatus::Playing, 0),
            &config(TimestampMode::Elapsed),
            now(),
        ));
        assert_eq!(activity.details, tracks[0].title);
        assert_eq!(activity.state, tracks[0].artist_name);
        assert_eq!(activity.large_text, tracks[0].album_title);
    }

    #[test]
    fn paused_and_stopped_clear_the_presence() {
        let config = config(TimestampMode::Elapsed);
        assert_eq!(
            activity(&state(PlaybackStatus::Paused, 10), &config, now()),
            PresenceUpdate::Clear
        );
        assert_eq!(
            activity(&state(PlaybackStatus::Stopped, 0), &config, now()),
            PresenceUpdate::Clear
        );
    }

    #[test]
    fn an_empty_queue_clears_the_presence() {
        let playing_nothing = PlayerState {
            status: PlaybackStatus::Playing,
            ..PlayerState::default()
        };
        assert_eq!(
            activity(&playing_nothing, &config(TimestampMode::Elapsed), now()),
            PresenceUpdate::Clear
        );
    }

    #[test]
    fn elapsed_counts_from_when_the_track_started() {
        let activity = set(activity(
            &state(PlaybackStatus::Playing, 30),
            &config(TimestampMode::Elapsed),
            now(),
        ));
        assert_eq!(activity.timestamps.start, Some(NOW - 30));
        assert_eq!(activity.timestamps.end, None);
    }

    #[test]
    fn remaining_counts_down_to_the_end_of_the_track() {
        let activity = set(activity(
            &state(PlaybackStatus::Playing, 30),
            &config(TimestampMode::Remaining),
            now(),
        ));
        assert_eq!(activity.timestamps.end, Some(NOW + 170));
        assert_eq!(activity.timestamps.start, None);
    }

    #[test]
    fn the_time_bar_can_be_turned_off() {
        let activity = set(activity(
            &state(PlaybackStatus::Playing, 30),
            &config(TimestampMode::Off),
            now(),
        ));
        assert!(activity.timestamps.is_empty());
    }

    #[test]
    fn a_position_past_the_end_does_not_underflow() {
        let activity = set(activity(
            &state(PlaybackStatus::Playing, 9_000),
            &config(TimestampMode::Remaining),
            now(),
        ));
        assert_eq!(activity.timestamps.end, Some(NOW));
    }

    #[test]
    fn the_large_image_is_only_sent_when_one_is_configured() {
        let bare = set(activity(
            &state(PlaybackStatus::Playing, 0),
            &config(TimestampMode::Elapsed),
            now(),
        ));
        assert!(bare.large_image.is_empty());

        let with_art = PresenceConfig {
            large_image: "dunlin-logo".to_string(),
            ..config(TimestampMode::Elapsed)
        };
        let activity = set(activity(
            &state(PlaybackStatus::Playing, 0),
            &with_art,
            now(),
        ));
        assert_eq!(activity.large_image, "dunlin-logo");
    }
}
