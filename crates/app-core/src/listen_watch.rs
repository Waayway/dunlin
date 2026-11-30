use crate::{
    Listen, ListenTracker, PlayContext, PlaybackStatus, PlayerState, Track, TrackDuration, TrackId,
};

/// The largest position step still treated as "playback advanced" rather than a seek.
/// Snapshots arrive roughly once a second while playing, so four seconds is generous
/// headroom for a slow frame without letting a real seek through.
const MAX_STEP_SECS: u64 = 4;

/// A position at or below this, after the position jumped backwards, means the track
/// restarted — which is a new listen rather than a continuation of the old one.
const RESTART_SECS: u64 = 2;

/// A listen that happened, with the track it was for.
///
/// `Listen` carries only the track *id* (that is all play reporting needs), so the
/// metadata a local history row wants comes alongside it rather than being looked up
/// again after the queue has already moved on.
#[derive(Debug, Clone, PartialEq)]
pub struct ObservedListen {
    pub listen: Listen,
    pub track: Track,
}

/// Turns a stream of `PlayerState` snapshots into `Listen`s, for anything downstream of
/// `Player::subscribe()`.
///
/// The *policy* — when a listen counts — is [`ListenTracker`]'s and is not restated here:
/// this type only works out how much time to credit it. Credit comes from how far the
/// position actually moved, so paused time (the position stands still) and a seek's jump
/// (too large a step to be playback) are never credited, exactly as `ListenTracker`
/// documents its callers must ensure. A listen is emitted the moment it crosses the
/// threshold rather than when the track ends, so a play survives the app being closed
/// mid-track; `ListenTracker::finish` guarantees that happens at most once per listen.
///
/// Clock-injected (`observe` is given the time), so tests are deterministic.
#[derive(Debug, Default)]
pub struct ListenWatch {
    current: Option<Current>,
}

#[derive(Debug)]
struct Current {
    /// A listen is keyed by track *and* queue position, so the same track twice in one
    /// queue is two listens.
    key: (TrackId, usize),
    track: Track,
    tracker: ListenTracker,
    last_position: TrackDuration,
    played: TrackDuration,
}

impl ListenWatch {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feeds one snapshot in; returns a listen if this snapshot is the one that made it
    /// count.
    pub fn observe(&mut self, state: &PlayerState, now_ms: u64) -> Option<ObservedListen> {
        let Some(track) = state.current_track() else {
            // Nothing loaded: a listen that already qualified has been emitted, and a
            // partial one is not worth keeping across a stop.
            self.current = None;
            return None;
        };

        let key = (track.id.clone(), state.queue_index.unwrap_or(0));
        let restarted = self
            .current
            .as_ref()
            .is_some_and(|current| is_restart(current, state.position));
        let changed = self
            .current
            .as_ref()
            .is_none_or(|current| current.key != key);
        if changed || restarted {
            self.current = Some(Current {
                key,
                track: track.clone(),
                tracker: ListenTracker::start(
                    track.id.clone(),
                    state.context.clone(),
                    track.quality,
                    track.duration,
                    now_ms,
                ),
                last_position: state.position,
                played: TrackDuration::ZERO,
            });
        }

        let current = self.current.as_mut()?;
        let step = state
            .position
            .as_secs()
            .saturating_sub(current.last_position.as_secs());
        if state.status == PlaybackStatus::Playing && step > 0 && step <= MAX_STEP_SECS {
            current
                .tracker
                .credit_playback(TrackDuration::from_secs(step));
            current.played = TrackDuration::from_secs(current.played.as_secs() + step);
        }
        current.last_position = state.position;

        if !current.tracker.has_crossed_threshold() {
            return None;
        }
        let listen = current.tracker.finish(now_ms, state.position)?;
        Some(ObservedListen {
            listen,
            track: current.track.clone(),
        })
    }

    /// Seconds credited to the listen in progress — what a history row records as
    /// "listened".
    pub fn listened(&self) -> TrackDuration {
        self.current
            .as_ref()
            .map_or(TrackDuration::ZERO, |current| current.played)
    }

    /// What the listen in progress was started from, for the history row's context.
    pub fn context(&self) -> PlayContext {
        self.current
            .as_ref()
            .map_or(PlayContext::None, |current| current.tracker.context())
    }
}

fn is_restart(current: &Current, position: TrackDuration) -> bool {
    position < current.last_position && position.as_secs() <= RESTART_SECS
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AlbumId, ArtistId, Quality};

    fn track(id: &str, duration_secs: u64) -> Track {
        Track {
            meta: Default::default(),
            id: TrackId::new(id),
            title: format!("Title {id}"),
            artist_id: ArtistId::new("ar1"),
            artist_name: "Artist".to_string(),
            album_id: AlbumId::new("al1"),
            album_title: "Album".to_string(),
            track_number: 1,
            disc_number: 1,
            duration: TrackDuration::from_secs(duration_secs),
            quality: Quality::Lossless,
            explicit: false,
            ai: false,
            cover: None,
        }
    }

    fn state(
        tracks: Vec<Track>,
        index: usize,
        position: u64,
        status: PlaybackStatus,
    ) -> PlayerState {
        PlayerState {
            queue: tracks,
            queue_index: Some(index),
            status,
            position: TrackDuration::from_secs(position),
            context: PlayContext::Album(AlbumId::new("al1")),
            ..PlayerState::default()
        }
    }

    /// Plays one second at a time from `from` to `to`, returning every listen emitted.
    fn play(
        watch: &mut ListenWatch,
        tracks: &[Track],
        index: usize,
        from: u64,
        to: u64,
    ) -> Vec<ObservedListen> {
        (from..=to)
            .filter_map(|second| {
                watch.observe(
                    &state(tracks.to_vec(), index, second, PlaybackStatus::Playing),
                    1_000 + second * 1_000,
                )
            })
            .collect()
    }

    #[test]
    fn a_long_track_counts_after_thirty_seconds_of_playing() {
        let tracks = vec![track("t1", 300)];
        let mut watch = ListenWatch::new();
        assert!(play(&mut watch, &tracks, 0, 0, 29).is_empty());
        let listens = play(&mut watch, &tracks, 0, 30, 30);
        assert_eq!(listens.len(), 1);
        assert_eq!(listens[0].track.id, TrackId::new("t1"));
        assert_eq!(
            listens[0].listen.context,
            PlayContext::Album(AlbumId::new("al1"))
        );
    }

    #[test]
    fn a_short_track_counts_after_half_of_it() {
        let tracks = vec![track("t1", 40)];
        let mut watch = ListenWatch::new();
        assert!(play(&mut watch, &tracks, 0, 0, 19).is_empty());
        assert_eq!(play(&mut watch, &tracks, 0, 20, 20).len(), 1);
    }

    #[test]
    fn one_listen_is_emitted_at_most_once_per_play() {
        let tracks = vec![track("t1", 300)];
        let mut watch = ListenWatch::new();
        assert_eq!(play(&mut watch, &tracks, 0, 0, 299).len(), 1);
    }

    #[test]
    fn paused_time_never_counts() {
        let tracks = vec![track("t1", 300)];
        let mut watch = ListenWatch::new();
        play(&mut watch, &tracks, 0, 0, 10);
        for minute in 0..60 {
            assert!(
                watch
                    .observe(
                        &state(tracks.clone(), 0, 10, PlaybackStatus::Paused),
                        100_000 + minute * 60_000
                    )
                    .is_none()
            );
        }
        assert_eq!(watch.listened().as_secs(), 10);
    }

    #[test]
    fn a_seek_forward_does_not_fake_listened_time() {
        let tracks = vec![track("t1", 300)];
        let mut watch = ListenWatch::new();
        play(&mut watch, &tracks, 0, 0, 5);
        // One snapshot far ahead: a seek, not playback.
        assert!(
            watch
                .observe(
                    &state(tracks.clone(), 0, 250, PlaybackStatus::Playing),
                    10_000
                )
                .is_none()
        );
        assert_eq!(watch.listened().as_secs(), 5);
        // Playing on from there still needs the full threshold of real listening.
        assert!(play(&mut watch, &tracks, 0, 251, 274).is_empty());
        assert_eq!(play(&mut watch, &tracks, 0, 275, 275).len(), 1);
    }

    #[test]
    fn skipping_early_records_nothing_and_the_next_track_starts_fresh() {
        let tracks = vec![track("t1", 300), track("t2", 300)];
        let mut watch = ListenWatch::new();
        assert!(play(&mut watch, &tracks, 0, 0, 10).is_empty());
        assert!(play(&mut watch, &tracks, 1, 0, 29).is_empty());
        let listens = play(&mut watch, &tracks, 1, 30, 30);
        assert_eq!(listens.len(), 1);
        assert_eq!(listens[0].track.id, TrackId::new("t2"));
    }

    #[test]
    fn restarting_a_track_is_a_second_listen() {
        let tracks = vec![track("t1", 300)];
        let mut watch = ListenWatch::new();
        assert_eq!(play(&mut watch, &tracks, 0, 0, 40).len(), 1);
        // Back to the start, then played through again: a second row in the history.
        assert_eq!(play(&mut watch, &tracks, 0, 0, 40).len(), 1);
    }

    #[test]
    fn the_same_track_twice_in_a_queue_is_two_listens() {
        let one = track("t1", 300);
        let tracks = vec![one.clone(), one];
        let mut watch = ListenWatch::new();
        assert_eq!(play(&mut watch, &tracks, 0, 0, 30).len(), 1);
        assert_eq!(play(&mut watch, &tracks, 1, 0, 30).len(), 1);
    }

    #[test]
    fn stopping_forgets_a_partial_listen() {
        let tracks = vec![track("t1", 300)];
        let mut watch = ListenWatch::new();
        play(&mut watch, &tracks, 0, 0, 20);
        assert!(watch.observe(&PlayerState::default(), 50_000).is_none());
        assert_eq!(watch.listened().as_secs(), 0);
        assert_eq!(watch.context(), PlayContext::None);

        // Playing it again starts from scratch rather than crossing on leftover credit.
        assert!(play(&mut watch, &tracks, 0, 0, 29).is_empty());
        assert_eq!(play(&mut watch, &tracks, 0, 30, 30).len(), 1);
    }

    #[test]
    fn the_listen_carries_the_tracks_metadata_and_its_start_time() {
        let tracks = vec![track("t1", 300)];
        let mut watch = ListenWatch::new();
        let listens = play(&mut watch, &tracks, 0, 0, 30);
        let observed = &listens[0];
        assert_eq!(observed.track.title, "Title t1");
        assert_eq!(observed.track.artist_name, "Artist");
        // The tracker was started on the first snapshot, at 1_000ms.
        assert_eq!(observed.listen.start_timestamp_ms, 1_000);
        assert_eq!(observed.listen.end_timestamp_ms, 31_000);
    }

    #[test]
    fn a_duplicate_snapshot_credits_nothing() {
        let tracks = vec![track("t1", 300)];
        let mut watch = ListenWatch::new();
        for _ in 0..40 {
            watch.observe(
                &state(tracks.clone(), 0, 10, PlaybackStatus::Playing),
                1_000,
            );
        }
        assert_eq!(watch.listened().as_secs(), 0);
    }
}
