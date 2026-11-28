mod shuffle;
#[cfg(test)]
mod tests;

use app_core::{RepeatMode, Track};

/// Pure queue/index bookkeeping: the context's play order, which entry is current, the
/// repeat mode, whether the order is shuffled, and the user queue — tracks added by hand
/// via "Play next"/"Add to queue" that play before the rest of the context. Everything
/// here is synchronous and side-effect free — `EnginePlayer` (through `queue_ops`) is
/// what turns an edit into engine commands, including redoing a now-stale gapless
/// prefetch.
///
/// Playback order is always: the current track, then `user_queue` in order, then the
/// context starting after `index`. A user-queue track is played at most once — it is
/// removed the moment it starts, regardless of `repeat` — and when `current_user_track`
/// is `Some`, `index` still points at the context track the context will resume from
/// once the user queue drains.
#[derive(Debug, Clone, Default)]
pub(crate) struct Queue {
    /// The context's play order: shuffled while `unshuffled` is `Some`, as loaded
    /// otherwise. Never includes user-queue tracks.
    tracks: Vec<Track>,
    /// `Some` exactly when `tracks` is non-empty. Always the context track most recently
    /// current — even while a user-queue track is actually playing, this is the point
    /// the context resumes from once the user queue drains.
    index: Option<usize>,
    /// The order `tracks` had before shuffle was turned on — `Some` exactly while
    /// shuffle is on, so turning it off restores it.
    unshuffled: Option<Vec<Track>>,
    repeat: RepeatMode,
    /// Tracks added by hand, FIFO, not yet played. Never shuffled, never repeated.
    user_queue: Vec<Track>,
    /// `Some` exactly when the current track came from the user queue rather than from
    /// `tracks[index]`.
    current_user_track: Option<Track>,
}

impl Queue {
    /// A loaded queue in one call, for tests. Production code loads into the queue the
    /// `StateHub` already owns ([`Self::load`]), which is what carries the shuffle
    /// setting and repeat mode across a newly started album or playlist.
    #[cfg(test)]
    pub(crate) fn new(tracks: Vec<Track>, start_index: usize) -> Self {
        let mut queue = Self::default();
        queue.load(tracks, start_index, 0);
        queue
    }

    /// Replaces the context, clearing the user queue (a manual "play next" list belongs
    /// to the context it was built against) and keeping the repeat mode and the shuffle
    /// setting (a new album started while shuffle is on is itself shuffled, rather than
    /// silently turning shuffle off). `seed` only matters when shuffle is on.
    pub(crate) fn load(&mut self, tracks: Vec<Track>, start_index: usize, seed: u64) {
        let was_shuffled = self.unshuffled.is_some();
        self.unshuffled = None;
        self.index = (!tracks.is_empty()).then(|| start_index.min(tracks.len() - 1));
        self.tracks = tracks;
        self.user_queue.clear();
        self.current_user_track = None;
        if was_shuffled {
            self.turn_shuffle_on(seed);
        }
    }

    /// As [`Self::load`], but with a user queue to restore alongside the context —
    /// what `Player::restore_queue` puts back from a saved session.
    pub(crate) fn restore(
        &mut self,
        tracks: Vec<Track>,
        start_index: usize,
        user_queue: Vec<Track>,
        seed: u64,
    ) {
        self.load(tracks, start_index, seed);
        self.user_queue = user_queue;
    }

    /// The context's play order (not including the user queue).
    pub(crate) fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    /// The context's current index — always the context track last current, even while
    /// a user-queue track is actually playing (see the struct docs).
    pub(crate) fn index(&self) -> Option<usize> {
        self.index
    }

    pub(crate) fn user_queue(&self) -> &[Track] {
        &self.user_queue
    }

    /// `Some` exactly when the current track came from the user queue — what
    /// `PlayerState.current_user_track` mirrors.
    pub(crate) fn current_user_track(&self) -> Option<&Track> {
        self.current_user_track.as_ref()
    }

    /// The track actually playing: a user-queue track if one is current, otherwise the
    /// context track at `index`.
    pub(crate) fn current(&self) -> Option<&Track> {
        self.current_user_track
            .as_ref()
            .or_else(|| self.index.and_then(|i| self.tracks.get(i)))
    }

    pub(crate) fn shuffle(&self) -> bool {
        self.unshuffled.is_some()
    }

    pub(crate) fn repeat(&self) -> RepeatMode {
        self.repeat
    }

    pub(crate) fn set_repeat(&mut self, repeat: RepeatMode) {
        self.repeat = repeat;
    }

    /// The track that plays next, which is also what is worth prefetching for a
    /// gapless boundary: the front of the user queue if it has anything, otherwise
    /// wherever the context would advance to on its own.
    pub(crate) fn peek_next(&self) -> Option<&Track> {
        self.user_queue
            .first()
            .or_else(|| self.tracks.get(self.auto_next_index()?))
    }

    /// Advances as the end of a track would. A pending user-queue track always goes
    /// next and is removed, regardless of `repeat`. Otherwise: `RepeatMode::One` stays
    /// on the same context entry, `All` wraps past the end, `Off` stops (index
    /// untouched, `None` returned).
    pub(crate) fn advance(&mut self) -> Option<&Track> {
        if !self.user_queue.is_empty() {
            self.current_user_track = Some(self.user_queue.remove(0));
            return self.current();
        }
        self.current_user_track = None;
        self.index = Some(self.auto_next_index()?);
        self.current()
    }

    /// Advances as an explicit "next track" press would. A pending user-queue track
    /// always goes next. Otherwise `RepeatMode::One` is ignored on purpose: someone
    /// pressing next wants a different track, not a replay.
    pub(crate) fn skip_next(&mut self) -> Option<&Track> {
        if !self.user_queue.is_empty() {
            self.current_user_track = Some(self.user_queue.remove(0));
            return self.current();
        }
        self.current_user_track = None;
        self.index = Some(self.skip_next_index()?);
        self.current()
    }

    /// Moves to the previous track. A user-queue track currently playing is never
    /// "played again": pressing previous instead returns to the context track the user
    /// queue interrupted, without moving further back into it. Otherwise this wraps to
    /// the last context track when repeat is on and returns `None` (index untouched) at
    /// the first track when it is off.
    pub(crate) fn move_to_previous(&mut self) -> Option<&Track> {
        if self.current_user_track.take().is_some() {
            return self.current();
        }
        let current = self.index?;
        if current > 0 {
            self.index = Some(current - 1);
        } else if self.repeat == RepeatMode::Off {
            return None;
        } else {
            self.index = Some(self.tracks.len() - 1);
        }
        self.current()
    }

    /// Inserts `tracks` at the front of the user queue. Returns whether nothing was
    /// playing beforehand, i.e. whether the caller has to start playing the new current
    /// track itself — in which case the first of `tracks` becomes current immediately
    /// and the rest queue up behind it.
    pub(crate) fn enqueue_next(&mut self, mut tracks: Vec<Track>) -> bool {
        if tracks.is_empty() {
            return false;
        }
        if self.current().is_none() {
            let first = tracks.remove(0);
            self.user_queue.splice(0..0, tracks);
            self.current_user_track = Some(first);
            return true;
        }
        self.user_queue.splice(0..0, tracks);
        false
    }

    /// Appends `tracks` to the end of the user queue. Same return value as
    /// [`Self::enqueue_next`].
    pub(crate) fn enqueue_last(&mut self, mut tracks: Vec<Track>) -> bool {
        if tracks.is_empty() {
            return false;
        }
        if self.current().is_none() {
            let first = tracks.remove(0);
            self.user_queue.extend(tracks);
            self.current_user_track = Some(first);
            return true;
        }
        self.user_queue.extend(tracks);
        false
    }

    pub(crate) fn clear_user_queue(&mut self) {
        self.user_queue.clear();
    }

    pub(crate) fn remove_from_user_queue(&mut self, index: usize) {
        if index < self.user_queue.len() {
            self.user_queue.remove(index);
        }
    }

    pub(crate) fn move_in_user_queue(&mut self, from: usize, to: usize) {
        let len = self.user_queue.len();
        if from >= len || to >= len || from == to {
            return;
        }
        let track = self.user_queue.remove(from);
        self.user_queue.insert(to, track);
    }

    /// Starts playing the user-queue entry at `index` right now, discarding whatever
    /// came before it in the user queue (it was skipped, not played).
    pub(crate) fn jump_to_user_queue(&mut self, index: usize) -> Option<&Track> {
        if index >= self.user_queue.len() {
            return None;
        }
        let track = self.user_queue.drain(0..=index).next_back()?;
        self.current_user_track = Some(track);
        self.current()
    }

    /// Removes the context entry at `index` (out of range: a no-op). Returns whether
    /// the track that was playing is the one that went away, so the caller knows it has
    /// to load whatever is now current (or stop, when the queue is empty) — always
    /// `false` while a user-queue track is the one actually playing, since removing a
    /// context track never interrupts it.
    pub(crate) fn remove(&mut self, index: usize) -> bool {
        if index >= self.tracks.len() {
            return false;
        }
        let removed = self.tracks.remove(index);
        if let Some(unshuffled) = &mut self.unshuffled
            && let Some(position) = unshuffled.iter().position(|t| t.id == removed.id)
        {
            unshuffled.remove(position);
        }
        let Some(current) = self.index else {
            return false;
        };
        if self.tracks.is_empty() {
            self.index = None;
            return self.current_user_track.is_none() && index == current;
        }
        if index < current {
            self.index = Some(current - 1);
            false
        } else if index == current {
            // The index keeps its value, which now points at the track that followed
            // the removed one — clamped when the removed one was last.
            self.index = Some(current.min(self.tracks.len() - 1));
            self.current_user_track.is_none()
        } else {
            false
        }
    }

    /// Moves the context entry at `from` to `to`, keeping the index on the same track.
    /// The unshuffled order is left alone: reordering a shuffled queue is a change to
    /// that shuffle, not to the order the queue was loaded in.
    pub(crate) fn move_track(&mut self, from: usize, to: usize) {
        if from >= self.tracks.len() || to >= self.tracks.len() || from == to {
            return;
        }
        let track = self.tracks.remove(from);
        self.tracks.insert(to, track);
        if let Some(current) = self.index {
            self.index = Some(shifted_index(current, from, to));
        }
    }

    /// Drops everything after the current track in the context (the user queue is
    /// untouched).
    pub(crate) fn clear_after_current(&mut self) {
        let Some(current) = self.index else {
            self.tracks.clear();
            self.unshuffled = None;
            return;
        };
        self.tracks.truncate(current + 1);
        if let Some(unshuffled) = &mut self.unshuffled {
            let kept: Vec<_> = self.tracks.iter().map(|t| t.id.clone()).collect();
            unshuffled.retain(|track| kept.contains(&track.id));
        }
    }

    /// Makes the context entry at `index` current (out of range: a no-op, `None`),
    /// abandoning whatever user-queue track was playing without marking it played.
    pub(crate) fn jump_to(&mut self, index: usize) -> Option<&Track> {
        if index >= self.tracks.len() {
            return None;
        }
        self.index = Some(index);
        self.current_user_track = None;
        self.current()
    }

    /// Turns shuffle on (the current track moves to the front, the rest is permuted) or
    /// off (the loaded order comes back, with the index following the current track).
    /// The user queue is never shuffled.
    pub(crate) fn set_shuffle(&mut self, enabled: bool, seed: u64) {
        if enabled == self.unshuffled.is_some() {
            return;
        }
        if enabled {
            self.turn_shuffle_on(seed);
        } else {
            self.turn_shuffle_off();
        }
    }

    fn turn_shuffle_on(&mut self, seed: u64) {
        self.unshuffled = Some(self.tracks.clone());
        let Some(current) = self.index else {
            return;
        };
        let current_track = self.tracks.remove(current);
        shuffle::shuffle(&mut self.tracks, seed);
        self.tracks.insert(0, current_track);
        self.index = Some(0);
    }

    fn turn_shuffle_off(&mut self) {
        let Some(unshuffled) = self.unshuffled.take() else {
            return;
        };
        let current_id = self
            .index
            .and_then(|i| self.tracks.get(i))
            .map(|track| track.id.clone());
        self.tracks = unshuffled;
        self.index = current_id
            .and_then(|id| self.tracks.iter().position(|track| track.id == id))
            .or_else(|| (!self.tracks.is_empty()).then_some(0));
    }

    fn auto_next_index(&self) -> Option<usize> {
        let index = self.index?;
        match self.repeat {
            RepeatMode::One => Some(index),
            RepeatMode::Off => (index + 1 < self.tracks.len()).then_some(index + 1),
            RepeatMode::All if index + 1 < self.tracks.len() => Some(index + 1),
            RepeatMode::All => Some(0),
        }
    }

    fn skip_next_index(&self) -> Option<usize> {
        let index = self.index?;
        if index + 1 < self.tracks.len() {
            Some(index + 1)
        } else if self.repeat == RepeatMode::Off {
            None
        } else {
            Some(0)
        }
    }
}

/// Where the entry at `current` ends up after the one at `from` is moved to `to`.
fn shifted_index(current: usize, from: usize, to: usize) -> usize {
    if current == from {
        to
    } else if from < current && current <= to {
        current - 1
    } else if to <= current && current < from {
        current + 1
    } else {
        current
    }
}
