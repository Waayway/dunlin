use std::time::SystemTime;

use app_core::{PlaybackStatus, PlayerState};

use crate::scrobble::listen::{Listen, ListenInfo, unix_secs};

/// The thresholds both services agree on, and the two tolerances this implementation
/// needs. Exposed so a test (or a future setting) can shorten them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackerRules {
    /// Tracks at or below this length are never scrobbled.
    pub min_track_secs: u64,
    /// A listen is due after this long, even for a very long track.
    pub max_required_secs: u64,
    /// The largest position step still treated as "playback advanced" rather than a seek.
    /// Snapshots arrive about once a second while playing — and the position they carry is
    /// **track** time, so at a faster playback speed each of those seconds moves it
    /// further; `observe` scales this by the speed for that reason.
    pub max_step_secs: u64,
    /// A position at or below this, after a jump backwards, means the track restarted.
    pub restart_secs: u64,
}

impl Default for TrackerRules {
    fn default() -> Self {
        Self {
            min_track_secs: 30,
            max_required_secs: 240,
            max_step_secs: 4,
            restart_secs: 2,
        }
    }
}

/// What the tracker decided happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackerEvent {
    /// Tell the service the user started this track.
    NowPlaying(ListenInfo),
    /// This listen is due: queue it.
    Scrobble(Listen),
}

#[derive(Debug, Clone)]
struct Progress {
    /// A listen is keyed by track *and* queue position, so the same track twice in a queue
    /// is two listens.
    key: (String, usize),
    info: ListenInfo,
    started_at: u64,
    listened_secs: u64,
    last_position: u64,
    announced: bool,
    scrobbled: bool,
}

/// Decides when a listen has happened, from nothing but `PlayerState` snapshots.
///
/// The rules both ListenBrainz and Last.fm document: now-playing when a track starts, a
/// scrobble once it has actually been played for half its length or four minutes,
/// whichever comes first, and only for tracks longer than 30 seconds. Listened time is
/// accumulated from how far the position actually moved, so pausing does not count (the
/// position stands still) and seeking does not count (the jump is too large to be
/// playback). Restarting a track starts a new listen.
///
/// Pure and clock-injected: `observe` is given the time, so tests are deterministic.
#[derive(Debug, Clone)]
pub struct ListenTracker {
    rules: TrackerRules,
    current: Option<Progress>,
}

impl Default for ListenTracker {
    fn default() -> Self {
        Self::new(TrackerRules::default())
    }
}

impl ListenTracker {
    pub fn new(rules: TrackerRules) -> Self {
        Self {
            rules,
            current: None,
        }
    }

    /// How long the current listen has actually been played, in seconds.
    pub fn listened_secs(&self) -> u64 {
        self.current
            .as_ref()
            .map_or(0, |progress| progress.listened_secs)
    }

    /// Feeds one snapshot in and returns what it means.
    pub fn observe(&mut self, state: &PlayerState, now: SystemTime) -> Vec<TrackerEvent> {
        let Some(track) = state.current_track() else {
            // Nothing loaded: forget the listen in progress. Anything due was already
            // emitted, and a partial listen is not worth keeping across a stop.
            self.current = None;
            return Vec::new();
        };

        let key = (track.id.to_string(), state.queue_index.unwrap_or(0));
        let position = state.position.as_secs();
        let fresh = match &self.current {
            Some(progress) => progress.key != key || self.is_restart(progress, position),
            None => true,
        };
        if fresh {
            self.current = Some(Progress {
                key,
                info: ListenInfo::from_track(track),
                started_at: unix_secs(now),
                listened_secs: 0,
                last_position: position,
                announced: false,
                scrobbled: false,
            });
        }
        // Read before the borrow below, which takes `self` mutably.
        let max_step = self.max_step_secs(state);
        let Some(progress) = self.current.as_mut() else {
            return Vec::new();
        };

        let mut events = Vec::new();
        if state.status == PlaybackStatus::Playing && !progress.announced {
            progress.announced = true;
            events.push(TrackerEvent::NowPlaying(progress.info.clone()));
        }
        let step = position.saturating_sub(progress.last_position);
        if step > 0 && step <= max_step {
            progress.listened_secs = progress.listened_secs.saturating_add(step);
        }
        progress.last_position = position;

        if !progress.scrobbled && is_due(progress, &self.rules) {
            progress.scrobbled = true;
            events.push(TrackerEvent::Scrobble(Listen::new(
                progress.info.clone(),
                progress.started_at,
            )));
        }
        events
    }

    fn is_restart(&self, progress: &Progress, position: u64) -> bool {
        position < progress.last_position && position <= self.rules.restart_secs
    }

    /// The seek guard, widened by the playback speed: at 2x a snapshot a second apart
    /// carries a position two seconds further on, which is playback and not a jump. Never
    /// narrowed below the configured value, so a slow speed cannot start calling ordinary
    /// progress a seek.
    ///
    /// What is deliberately *not* scaled is the listened time itself: it is accumulated in
    /// track time, so "half the track" means half the track at any speed — which is what
    /// both services mean by a listen, and what makes a sped-up play scrobble the same
    /// track it would have scrobbled anyway.
    fn max_step_secs(&self, state: &PlayerState) -> u64 {
        let scaled = self.rules.max_step_secs as f64 * state.speed.as_f64();
        (scaled.round() as u64).max(self.rules.max_step_secs)
    }
}

fn is_due(progress: &Progress, rules: &TrackerRules) -> bool {
    let duration = progress.info.duration_secs;
    if duration <= rules.min_track_secs {
        return false;
    }
    let required = (duration / 2).min(rules.max_required_secs);
    progress.listened_secs >= required
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::{Track, TrackDuration};
    use std::time::{Duration, UNIX_EPOCH};

    const START: u64 = 1_700_000_000;

    fn at(secs: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(secs)
    }

    fn track_of(duration_secs: u64) -> Track {
        let mut track = app_fakes::build_tracks().swap_remove(0);
        track.duration = TrackDuration::from_secs(duration_secs);
        track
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
            ..PlayerState::default()
        }
    }

    /// Plays `track` from `from` to `to` one second at a time, returning everything the
    /// tracker emitted.
    fn play(
        tracker: &mut ListenTracker,
        tracks: &[Track],
        index: usize,
        from: u64,
        to: u64,
    ) -> Vec<TrackerEvent> {
        let mut events = Vec::new();
        for second in from..=to {
            events.extend(tracker.observe(
                &state(tracks.to_vec(), index, second, PlaybackStatus::Playing),
                at(START + second),
            ));
        }
        events
    }

    fn scrobbles(events: &[TrackerEvent]) -> Vec<&Listen> {
        events
            .iter()
            .filter_map(|event| match event {
                TrackerEvent::Scrobble(listen) => Some(listen),
                _ => None,
            })
            .collect()
    }

    /// A track played at 2x scrobbles on the same rule as one played at 1x: the
    /// thresholds are in track time, so half of a 200-second track is 100 seconds of the
    /// track whatever the speed — and the bigger per-snapshot steps a faster speed
    /// produces are credited rather than written off as seeks.
    #[test]
    fn a_sped_up_listen_scrobbles_on_the_tracks_own_half_way_point() {
        let tracks = vec![track_of(200)];
        let mut tracker = ListenTracker::default();
        // Snapshots a second apart at 2x: the position moves two seconds each time.
        let mut events = Vec::new();
        for tick in 0..=50 {
            let mut state = state(tracks.clone(), 0, tick * 2, PlaybackStatus::Playing);
            state.speed = app_core::PlaybackSpeed::MAX;
            events.extend(tracker.observe(&state, at(START + tick)));
        }
        assert_eq!(tracker.listened_secs(), 100, "credited in track seconds");
        let scrobbled = scrobbles(&events);
        assert_eq!(
            scrobbled.len(),
            1,
            "exactly one scrobble, at the half-way point"
        );
        assert_eq!(scrobbled[0].started_at, START);
    }

    /// The guard still works at speed: a jump far beyond what even 2x could have played
    /// is a seek and is not credited.
    #[test]
    fn a_seek_at_double_speed_is_still_not_credited() {
        let tracks = vec![track_of(200)];
        let mut tracker = ListenTracker::default();
        let mut first = state(tracks.clone(), 0, 0, PlaybackStatus::Playing);
        first.speed = app_core::PlaybackSpeed::MAX;
        tracker.observe(&first, at(START));

        let mut jumped = state(tracks, 0, 150, PlaybackStatus::Playing);
        jumped.speed = app_core::PlaybackSpeed::MAX;
        let events = tracker.observe(&jumped, at(START + 1));
        assert_eq!(tracker.listened_secs(), 0);
        assert!(scrobbles(&events).is_empty());
    }

    #[test]
    fn a_track_starting_sends_now_playing_once() {
        let tracks = vec![track_of(200)];
        let mut tracker = ListenTracker::default();
        let events = play(&mut tracker, &tracks, 0, 0, 3);
        assert_eq!(
            events
                .iter()
                .filter(|event| matches!(event, TrackerEvent::NowPlaying(_)))
                .count(),
            1
        );
        assert!(matches!(events[0], TrackerEvent::NowPlaying(_)));
    }

    #[test]
    fn a_paused_track_does_not_announce_until_it_plays() {
        let tracks = vec![track_of(200)];
        let mut tracker = ListenTracker::default();
        let events = tracker.observe(
            &state(tracks.clone(), 0, 0, PlaybackStatus::Paused),
            at(START),
        );
        assert!(events.is_empty());

        let events = tracker.observe(&state(tracks, 0, 0, PlaybackStatus::Playing), at(START));
        assert!(matches!(events[0], TrackerEvent::NowPlaying(_)));
    }

    #[test]
    fn half_a_track_is_due() {
        let tracks = vec![track_of(200)];
        let mut tracker = ListenTracker::default();
        assert!(scrobbles(&play(&mut tracker, &tracks, 0, 0, 99)).is_empty());
        let events = play(&mut tracker, &tracks, 0, 100, 100);
        assert_eq!(scrobbles(&events).len(), 1);
        assert_eq!(scrobbles(&events)[0].started_at, START);
    }

    #[test]
    fn four_minutes_is_due_for_a_long_track() {
        let tracks = vec![track_of(3_600)];
        let mut tracker = ListenTracker::default();
        assert!(scrobbles(&play(&mut tracker, &tracks, 0, 0, 239)).is_empty());
        assert_eq!(
            scrobbles(&play(&mut tracker, &tracks, 0, 240, 240)).len(),
            1
        );
    }

    #[test]
    fn a_track_is_scrobbled_at_most_once() {
        let tracks = vec![track_of(200)];
        let mut tracker = ListenTracker::default();
        let events = play(&mut tracker, &tracks, 0, 0, 199);
        assert_eq!(scrobbles(&events).len(), 1);
    }

    #[test]
    fn a_short_track_is_never_scrobbled() {
        let tracks = vec![track_of(30)];
        let mut tracker = ListenTracker::default();
        assert!(scrobbles(&play(&mut tracker, &tracks, 0, 0, 30)).is_empty());
    }

    #[test]
    fn a_thirty_one_second_track_is_scrobbled_after_sixteen_seconds() {
        let tracks = vec![track_of(31)];
        let mut tracker = ListenTracker::default();
        assert!(scrobbles(&play(&mut tracker, &tracks, 0, 0, 14)).is_empty());
        assert_eq!(scrobbles(&play(&mut tracker, &tracks, 0, 15, 15)).len(), 1);
    }

    #[test]
    fn skipping_early_does_not_scrobble() {
        let tracks = vec![track_of(200), track_of(200)];
        let mut tracker = ListenTracker::default();
        let events = play(&mut tracker, &tracks, 0, 0, 20);
        assert!(scrobbles(&events).is_empty());
        // Skip to the next track: a new now-playing, still no scrobble.
        let events = play(&mut tracker, &tracks, 1, 0, 1);
        assert!(scrobbles(&events).is_empty());
        assert!(matches!(events[0], TrackerEvent::NowPlaying(_)));
    }

    #[test]
    fn seeking_forward_does_not_fake_listened_time() {
        let tracks = vec![track_of(200)];
        let mut tracker = ListenTracker::default();
        play(&mut tracker, &tracks, 0, 0, 5);
        // One snapshot with the position far ahead: a seek, not playback.
        let events = tracker.observe(
            &state(tracks.clone(), 0, 150, PlaybackStatus::Playing),
            at(START + 6),
        );
        assert!(scrobbles(&events).is_empty());
        assert_eq!(tracker.listened_secs(), 5);
        // Playing on from there still needs the full half-length of real listening.
        let events = play(&mut tracker, &tracks, 0, 151, 199);
        assert!(scrobbles(&events).is_empty());
    }

    #[test]
    fn pause_time_does_not_count() {
        let tracks = vec![track_of(200)];
        let mut tracker = ListenTracker::default();
        play(&mut tracker, &tracks, 0, 0, 40);
        // An hour of snapshots at the same position while paused.
        for minute in 0..60 {
            let events = tracker.observe(
                &state(tracks.clone(), 0, 40, PlaybackStatus::Paused),
                at(START + 100 + minute * 60),
            );
            assert!(events.is_empty());
        }
        assert_eq!(tracker.listened_secs(), 40);
    }

    #[test]
    fn a_restart_of_the_same_track_is_a_new_listen() {
        let tracks = vec![track_of(200)];
        let mut tracker = ListenTracker::default();
        let events = play(&mut tracker, &tracks, 0, 0, 120);
        assert_eq!(scrobbles(&events).len(), 1);

        // Back to the start: a new listen, announced again, and due again on its own merit.
        let events = tracker.observe(
            &state(tracks.clone(), 0, 0, PlaybackStatus::Playing),
            at(START + 500),
        );
        assert!(matches!(events[0], TrackerEvent::NowPlaying(_)));
        assert_eq!(tracker.listened_secs(), 0);

        let events = play(&mut tracker, &tracks, 0, 1, 100);
        let scrobbled = scrobbles(&events);
        assert_eq!(scrobbled.len(), 1);
        assert_eq!(scrobbled[0].started_at, START + 500);
    }

    #[test]
    fn the_same_track_twice_in_a_queue_is_two_listens() {
        let track = track_of(200);
        let tracks = vec![track.clone(), track];
        let mut tracker = ListenTracker::default();
        assert_eq!(scrobbles(&play(&mut tracker, &tracks, 0, 0, 100)).len(), 1);
        assert_eq!(scrobbles(&play(&mut tracker, &tracks, 1, 0, 100)).len(), 1);
    }

    #[test]
    fn stopping_forgets_a_partial_listen() {
        let tracks = vec![track_of(200)];
        let mut tracker = ListenTracker::default();
        play(&mut tracker, &tracks, 0, 0, 40);
        assert!(
            tracker
                .observe(&PlayerState::default(), at(START + 50))
                .is_empty()
        );
        assert_eq!(tracker.listened_secs(), 0);

        // Playing it again starts from scratch.
        let events = play(&mut tracker, &tracks, 0, 0, 60);
        assert!(scrobbles(&events).is_empty());
        assert!(matches!(events[0], TrackerEvent::NowPlaying(_)));
    }

    #[test]
    fn a_listen_carries_the_tracks_metadata() {
        let tracks = vec![track_of(200)];
        let mut tracker = ListenTracker::default();
        let events = play(&mut tracker, &tracks, 0, 0, 100);
        let listen = scrobbles(&events)[0];
        assert_eq!(listen.info.title, tracks[0].title);
        assert_eq!(listen.info.artist, tracks[0].artist_name);
        assert_eq!(listen.info.album, tracks[0].album_title);
        assert_eq!(listen.info.duration_secs, 200);
    }

    #[test]
    fn the_timestamp_is_when_playback_started_not_when_it_was_due() {
        let tracks = vec![track_of(200)];
        let mut tracker = ListenTracker::default();
        let events = play(&mut tracker, &tracks, 0, 0, 100);
        assert_eq!(scrobbles(&events)[0].started_at, START);
    }

    #[test]
    fn a_duplicate_snapshot_does_not_double_count() {
        let tracks = vec![track_of(200)];
        let mut tracker = ListenTracker::default();
        for _ in 0..10 {
            tracker.observe(
                &state(tracks.clone(), 0, 10, PlaybackStatus::Playing),
                at(START),
            );
        }
        assert_eq!(tracker.listened_secs(), 0);
    }
}
