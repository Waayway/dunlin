use std::sync::mpsc::Receiver;

use crate::{
    BoxFuture, CoreError, NetworkStats, OutputInfo, PlayContext, PlaybackSpeed, Quality,
    RepeatMode, ShuffleMode, StreamInfo, Track, TrackDuration,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlaybackStatus {
    #[default]
    Stopped,
    Playing,
    Paused,
}

/// Where one `PlayerState.queue` entry came from, for the queue page's "Recommended"
/// section label (phase 25/D18 autoplay). Parallel to `queue`, same length, same
/// index — `Context` for what the queue was loaded/restored with, `Autoplay` for what
/// a finished queue was extended with once it ran out. `User` exists for completeness
/// (`user_queue` is implicitly all `User`) but today nothing ever builds one: `queue`
/// itself never holds a manually-queued track.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QueueOrigin {
    #[default]
    Context,
    User,
    Autoplay,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlayerState {
    /// The remaining tracks of the context the queue was started from (the album,
    /// playlist, artist, mix, search list, favorites list, ...), in play order. Does
    /// **not** include the user queue — see `user_queue`. Shuffling only ever reorders
    /// this list.
    pub queue: Vec<Track>,
    /// `queue`'s own origin, one per entry (phase 25/D18) — see [`QueueOrigin`]. Always
    /// the same length as `queue`; a mismatch (an older `Player` that never set it)
    /// reads as `QueueOrigin::Context` for the missing tail rather than panicking — see
    /// [`PlayerState::queue_origin`].
    pub queue_origins: Vec<QueueOrigin>,
    pub queue_index: Option<usize>,
    /// Tracks the user added by hand ("Play next" / "Add to queue"), FIFO: these play
    /// *before* the rest of `queue` and are removed the moment they have played (they
    /// are never repeated, even under `RepeatMode::All`).
    pub user_queue: Vec<Track>,
    /// Set exactly when the currently-playing track came from `user_queue` rather than
    /// from `queue[queue_index]` — `current_track()` prefers this, and `queue_index`
    /// keeps pointing at the context track play will resume from once `user_queue`
    /// drains.
    pub current_user_track: Option<Track>,
    pub status: PlaybackStatus,
    pub position: TrackDuration,
    /// The **linear amplitude gain** the engine is applying, `0.0..=1.0` — never a
    /// slider position and never a percentage. The volume *slider* is logarithmic and
    /// speaks a position instead; the player bar converts with
    /// [`crate::volume::gain_to_position`] on the way out and
    /// [`crate::volume::position_to_gain`] on the way in. MPRIS's `Volume` property is
    /// this same linear number by spec, so that boundary passes it through unchanged.
    pub volume: f32,
    /// How fast playback is running (`1.0` = the recording's own tempo, pitch rising and
    /// falling with it). Live playback state rather than a persisted setting: every
    /// launch starts at [`PlaybackSpeed::NORMAL`], because a 1.5x left on by yesterday's
    /// long mix would silently re-pitch today's first album with nothing on screen to
    /// explain it (the same reasoning keeps the sleep timer unpersisted).
    ///
    /// [`PlayerState::position`], [`Track::duration`] and everything derived from them
    /// stay in **track time**, so the seek bar, the scrobble thresholds and the play
    /// history do not move when the speed does. Wall-clock consumers divide by this:
    /// [`PlaybackSpeed::as_f32`].
    pub speed: PlaybackSpeed,
    pub quality: Quality,
    /// The real format of what is currently playing (from the engine's decode), not the
    /// catalog's nominal `Track::quality` — `None` until the engine reports it.
    pub stream: Option<StreamInfo>,
    /// Set while the current track's stream is still being resolved/buffered.
    pub buffering: bool,
    /// The last transport/resolver/engine error, if any. Dismissible by the UI.
    pub error: Option<String>,
    /// Which shuffle `queue` is in, if any. The order it was loaded in is kept
    /// internally, so going back to `ShuffleMode::Off` restores it (see
    /// `Player::set_shuffle`). The user queue is never shuffled.
    pub shuffle: ShuffleMode,
    pub repeat: RepeatMode,
    /// What the queue was started from, as passed to `load_queue`. Carried in the
    /// snapshot so a consumer of `subscribe()` (the local play history) can record it
    /// without the player having to tell it separately.
    pub context: PlayContext,
    /// A display name for `context` (e.g. "Battle Undertale", "Shayfer James") — what
    /// the queue page's "Next from <title>" section heading reads. `None` for an empty
    /// or context-less queue.
    pub context_title: Option<String>,
    /// The output actually in use right now, from the engine's own
    /// `EngineEvent::OutputChanged` or a host's `Player::set_output_hint` — whichever
    /// last said something. `None` before either has: at startup, or on a sink that
    /// cannot tell (see `audio_engine::sink::AudioSink::output_name`). What the
    /// per-output equalizer resolves against (`app_settings::Settings::active_equalizer`)
    /// and what the settings page's "Editing: This output" tab names.
    pub current_output: Option<OutputInfo>,
}

impl PlayerState {
    pub fn current_track(&self) -> Option<&Track> {
        self.current_user_track
            .as_ref()
            .or_else(|| self.queue_index.and_then(|index| self.queue.get(index)))
    }

    /// The total number of tracks still to play: the user queue plus the rest of the
    /// context — what the player bar's `Queue (n)` button counts.
    pub fn remaining_count(&self) -> usize {
        self.user_queue.len()
            + self
                .queue
                .len()
                .saturating_sub(self.queue_index.map_or(self.queue.len(), |index| index + 1))
    }

    /// `queue_origins[index]`, defaulting to [`QueueOrigin::Context`] for an index
    /// `queue_origins` does not reach — see that field's own doc comment.
    pub fn queue_origin(&self, index: usize) -> QueueOrigin {
        self.queue_origins
            .get(index)
            .copied()
            .unwrap_or(QueueOrigin::Context)
    }
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            queue: Vec::new(),
            queue_origins: Vec::new(),
            queue_index: None,
            user_queue: Vec::new(),
            current_user_track: None,
            status: PlaybackStatus::default(),
            position: TrackDuration::ZERO,
            volume: 1.0,
            speed: PlaybackSpeed::NORMAL,
            quality: Quality::Lossless,
            stream: None,
            buffering: false,
            error: None,
            shuffle: ShuffleMode::default(),
            repeat: RepeatMode::default(),
            context: PlayContext::default(),
            context_title: None,
            current_output: None,
        }
    }
}

/// Transport control over the current queue, plus a push stream of state snapshots.
pub trait Player: Send + Sync {
    /// `context`/`context_title` are what the queue was started from
    /// (album/playlist/search/...) and its display name; `context` is passed through
    /// unchanged to play reporting, `context_title` is only for display (the queue
    /// page's "Next from <title>" heading). Starting a new context keeps the user
    /// queue: a manual "play next"/"add to queue" list survives starting something
    /// else, and still plays before the newly loaded context does. Only
    /// [`Player::clear_user_queue`] and signing out empty it.
    fn load_queue(
        &self,
        tracks: Vec<Track>,
        start_index: usize,
        context: PlayContext,
        context_title: String,
    ) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Puts a saved queue back, **paused and unresolved**: no stream is fetched and
    /// nothing is sent to the audio device, so restoring at startup costs no network
    /// call and no TIDAL request. The first `play()` resolves the current track.
    ///
    /// Separate from `load_queue` because `load_queue` means "the user picked this, play
    /// it"; this means "this is where you were". Defaulted to `load_queue`'s behaviour
    /// minus the position for implementations with nothing to be lazy about.
    #[allow(clippy::too_many_arguments)]
    fn restore_queue(
        &self,
        tracks: Vec<Track>,
        start_index: usize,
        context: PlayContext,
        context_title: String,
        user_queue: Vec<Track>,
        position: TrackDuration,
    ) -> BoxFuture<'_, Result<(), CoreError>>;

    fn play(&self) -> BoxFuture<'_, Result<(), CoreError>>;
    fn pause(&self) -> BoxFuture<'_, Result<(), CoreError>>;
    fn next(&self) -> BoxFuture<'_, Result<(), CoreError>>;
    fn previous(&self) -> BoxFuture<'_, Result<(), CoreError>>;
    fn seek(&self, position: TrackDuration) -> BoxFuture<'_, Result<(), CoreError>>;
    /// `volume` is a **linear amplitude gain** (`0.0..=1.0`), the multiplier the engine
    /// applies — not a slider position. See [`PlayerState::volume`] and
    /// [`crate::volume`]: the curve lives in the UI, the trait stays linear.
    fn set_volume(&self, volume: f32) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Changes the playback speed, audibly and immediately — mid-track, with the pitch
    /// following it. Transport rather than a setting (see [`PlayerState::speed`]): it is
    /// not persisted, and the player bar's own menu is what sets it.
    fn set_speed(&self, speed: PlaybackSpeed) -> BoxFuture<'_, Result<(), CoreError>>;

    /// Inserts `tracks` at the **front** of the user queue, so they play right after
    /// the current track and ahead of anything already in it — a second "Play next"
    /// ends up ahead of the first. With nothing playing at all this behaves like
    /// `load_queue` (there is no "next" to insert before).
    fn enqueue_next(&self, tracks: Vec<Track>) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Appends `tracks` to the **end** of the user queue (same empty-queue behaviour as
    /// `enqueue_next`).
    fn enqueue_last(&self, tracks: Vec<Track>) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Drops the **context** queue entry at `index`; out-of-range indices are a no-op.
    /// Removing the track that is playing moves playback onto whatever takes its place
    /// (a user-queue track if any are pending, otherwise the next context track).
    fn remove_from_queue(&self, index: usize) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Reorders the **context** queue, keeping playback on the same track it was on.
    fn move_in_queue(&self, from: usize, to: usize) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Drops everything after the current track in the **context** queue (the user
    /// queue is untouched), which keeps playing.
    fn clear_queue_after_current(&self) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Starts playing the **context** queue entry at `index`; out-of-range indices are
    /// a no-op.
    fn jump_to(&self, index: usize) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Shuffles the pending **context** queue (the current track stays put, at the
    /// front of the new order) in `mode`, or restores the order it was loaded in with
    /// `ShuffleMode::Off`. The user queue is never shuffled. Switching straight from one
    /// shuffle mode to another keeps the cycle: only the tracks still to come are
    /// re-ordered, so nothing played since shuffle went on comes round again early.
    fn set_shuffle(&self, mode: ShuffleMode) -> BoxFuture<'_, Result<(), CoreError>>;
    /// A new order for the tracks still to come, without restarting the one playing —
    /// the "reshuffle" the user asks for when the shuffle they got is not to their
    /// taste. A no-op with shuffle off.
    fn reshuffle(&self) -> BoxFuture<'_, Result<(), CoreError>>;
    fn set_repeat(&self, repeat: RepeatMode) -> BoxFuture<'_, Result<(), CoreError>>;

    /// Empties the user queue, leaving the context queue untouched.
    fn clear_user_queue(&self) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Drops the user-queue entry at `index`; out-of-range indices are a no-op.
    fn remove_from_user_queue(&self, index: usize) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Reorders the user queue.
    fn move_in_user_queue(&self, from: usize, to: usize) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Starts playing the user-queue entry at `index` right now (it is removed from the
    /// user queue, same as if it had played normally); out-of-range indices are a no-op.
    fn jump_to_user_queue(&self, index: usize) -> BoxFuture<'_, Result<(), CoreError>>;

    /// A snapshot of the current state.
    fn state(&self) -> PlayerState;

    /// A channel that receives a new snapshot after every state change.
    fn subscribe(&self) -> Receiver<PlayerState>;

    /// Tells the player which output is in use, for a host that knows better than the
    /// engine's own `EngineEvent::OutputChanged` can — Android, whose sink has no device
    /// name to resolve but whose `AudioManager` route callback knows exactly whether it
    /// is the speaker, a wired jack, a car or a pair of headphones. Desktop never calls
    /// this; the engine's own event is authoritative there. Synchronous and immediate,
    /// like `state`/`subscribe`: it only updates `PlayerState.current_output` and
    /// re-sends the equalizer that output resolves to, same as the engine event does.
    fn set_output_hint(&self, output: Option<OutputInfo>);

    /// How much the network side has had to wait since this player started — the
    /// counterpart to a host's own audio-sink underrun count (D17/phase 22a), for a
    /// diagnostics screen. Defaulted to all zero: a fake player has no network source to
    /// report on, and only `playback::EnginePlayer` overrides it.
    fn network_stats(&self) -> NetworkStats {
        NetworkStats::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AlbumId, ArtistId, TrackId};

    fn track(id: &str) -> Track {
        Track {
            meta: Default::default(),
            id: TrackId::new(id),
            title: id.to_string(),
            artist_id: ArtistId::new("a1"),
            artist_name: "Artist".to_string(),
            album_id: AlbumId::new("al1"),
            album_title: "Album".to_string(),
            track_number: 1,
            disc_number: 1,
            duration: TrackDuration::from_secs(200),
            quality: Quality::Lossless,
            explicit: false,
            ai: false,
            cover: None,
        }
    }

    #[test]
    fn current_track_prefers_a_playing_user_queue_track() {
        let state = PlayerState {
            queue: vec![track("t1"), track("t2")],
            queue_index: Some(0),
            current_user_track: Some(track("u1")),
            ..PlayerState::default()
        };
        assert_eq!(state.current_track(), Some(&track("u1")));
    }

    #[test]
    fn current_track_falls_back_to_the_context_when_no_user_track_is_playing() {
        let state = PlayerState {
            queue: vec![track("t1"), track("t2")],
            queue_index: Some(1),
            ..PlayerState::default()
        };
        assert_eq!(state.current_track(), Some(&track("t2")));
    }

    #[test]
    fn remaining_count_adds_the_user_queue_to_the_rest_of_the_context() {
        let state = PlayerState {
            queue: vec![track("t1"), track("t2"), track("t3")],
            queue_index: Some(0),
            user_queue: vec![track("u1"), track("u2")],
            ..PlayerState::default()
        };
        assert_eq!(
            state.remaining_count(),
            4,
            "2 user-queue + 2 remaining context"
        );
    }

    #[test]
    fn remaining_count_is_zero_for_an_empty_player() {
        assert_eq!(PlayerState::default().remaining_count(), 0);
    }
}
