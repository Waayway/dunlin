use app_core::{PlayerState, RepeatMode, ShuffleMode, Track, TrackDuration};
use app_queue::{shuffle_order, shuffle_order_from};

/// The queue edits `FakePlayer` offers, as plain functions over a `PlayerState` plus
/// the order it had before shuffle was turned on. `playback`'s real `Queue` cannot be
/// reused here (that crate already dev-depends on this one, so depending back would be
/// a cycle), so this mirrors its rules — the user queue plays before the rest of the
/// context and is removed once played, current track first when shuffling the context,
/// the loaded order restored when unshuffling, the index following the track that is
/// playing — in the few lines the fake needs. The shuffle *order* itself is not
/// mirrored: it is `app_queue`'s, the same function the real queue calls.
pub(crate) struct Edit<'a> {
    pub(crate) state: &'a mut PlayerState,
    /// `Some` exactly while shuffle is on.
    pub(crate) unshuffled: &'a mut Option<Vec<Track>>,
}

impl Edit<'_> {
    /// Keeps the user queue: a "Play next"/"Add to queue" list survives starting
    /// something else (owner decision, phase 34) — only `clear_user_queue` and
    /// signing out empty it, same as the real `playback::Queue::load`.
    pub(crate) fn load(&mut self, tracks: Vec<Track>, start_index: usize) {
        *self.unshuffled = None;
        self.state.queue_index = (!tracks.is_empty()).then(|| start_index.min(tracks.len() - 1));
        self.state.queue = tracks;
        self.state.current_user_track = None;
        self.state.position = TrackDuration::ZERO;
        if self.state.shuffle.is_on() {
            self.shuffle_on();
        }
    }

    pub(crate) fn restore(
        &mut self,
        tracks: Vec<Track>,
        start_index: usize,
        user_queue: Vec<Track>,
    ) {
        self.load(tracks, start_index);
        self.state.user_queue = user_queue;
    }

    /// Inserts `tracks` at the front of the user queue (or starts them immediately when
    /// nothing is playing at all).
    pub(crate) fn enqueue_next(&mut self, mut tracks: Vec<Track>) -> bool {
        if tracks.is_empty() {
            return false;
        }
        if self.state.current_track().is_none() {
            let first = tracks.remove(0);
            self.state.user_queue.splice(0..0, tracks);
            self.state.current_user_track = Some(first);
            self.state.position = TrackDuration::ZERO;
            return true;
        }
        self.state.user_queue.splice(0..0, tracks);
        false
    }

    /// Appends `tracks` to the end of the user queue. Same return value as
    /// [`Self::enqueue_next`].
    pub(crate) fn enqueue_last(&mut self, mut tracks: Vec<Track>) -> bool {
        if tracks.is_empty() {
            return false;
        }
        if self.state.current_track().is_none() {
            let first = tracks.remove(0);
            self.state.user_queue.extend(tracks);
            self.state.current_user_track = Some(first);
            self.state.position = TrackDuration::ZERO;
            return true;
        }
        self.state.user_queue.extend(tracks);
        false
    }

    pub(crate) fn clear_user_queue(&mut self) {
        self.state.user_queue.clear();
    }

    pub(crate) fn remove_from_user_queue(&mut self, index: usize) {
        if index < self.state.user_queue.len() {
            self.state.user_queue.remove(index);
        }
    }

    pub(crate) fn move_in_user_queue(&mut self, from: usize, to: usize) {
        let len = self.state.user_queue.len();
        if from >= len || to >= len || from == to {
            return;
        }
        let track = self.state.user_queue.remove(from);
        self.state.user_queue.insert(to, track);
    }

    pub(crate) fn jump_to_user_queue(&mut self, index: usize) {
        if index >= self.state.user_queue.len() {
            return;
        }
        let taken: Vec<Track> = self.state.user_queue.drain(0..=index).collect();
        self.state.current_user_track = taken.into_iter().next_back();
        self.state.position = TrackDuration::ZERO;
    }

    /// Removes the context entry at `index` (out of range: a no-op). Never interrupts a
    /// user-queue track that is actually playing.
    pub(crate) fn remove(&mut self, index: usize) {
        if index >= self.state.queue.len() {
            return;
        }
        let removed = self.state.queue.remove(index);
        if let Some(unshuffled) = self.unshuffled.as_mut()
            && let Some(position) = unshuffled.iter().position(|t| t.id == removed.id)
        {
            unshuffled.remove(position);
        }
        let Some(current) = self.state.queue_index else {
            return;
        };
        if self.state.queue.is_empty() {
            self.state.queue_index = None;
        } else if index < current {
            self.state.queue_index = Some(current - 1);
        } else if index == current {
            self.state.queue_index = Some(current.min(self.state.queue.len() - 1));
            if self.state.current_user_track.is_none() {
                self.state.position = TrackDuration::ZERO;
            }
        }
    }

    pub(crate) fn move_track(&mut self, from: usize, to: usize) {
        let len = self.state.queue.len();
        if from >= len || to >= len || from == to {
            return;
        }
        let track = self.state.queue.remove(from);
        self.state.queue.insert(to, track);
        if let Some(current) = self.state.queue_index {
            self.state.queue_index = Some(if current == from {
                to
            } else if from < current && current <= to {
                current - 1
            } else if to <= current && current < from {
                current + 1
            } else {
                current
            });
        }
    }

    /// Drops everything in the context after the current track; the user queue is
    /// untouched.
    pub(crate) fn clear_after_current(&mut self) {
        match self.state.queue_index {
            Some(current) => self.state.queue.truncate(current + 1),
            None => self.state.queue.clear(),
        }
        if let Some(unshuffled) = self.unshuffled.as_mut() {
            let kept: Vec<_> = self.state.queue.iter().map(|t| t.id.clone()).collect();
            unshuffled.retain(|track| kept.contains(&track.id));
        }
    }

    /// Jumps within the context, abandoning a playing user-queue track without
    /// marking it played.
    pub(crate) fn jump_to(&mut self, index: usize) {
        if index < self.state.queue.len() {
            self.state.queue_index = Some(index);
            self.state.current_user_track = None;
            self.state.position = TrackDuration::ZERO;
        }
    }

    /// Advances as an explicit skip would: a pending user-queue track always goes next;
    /// otherwise `RepeatMode::One` is ignored (a skip should reach a different track),
    /// and the end wraps whenever repeat is on at all.
    pub(crate) fn skip_next(&mut self) {
        if !self.state.user_queue.is_empty() {
            self.state.current_user_track = Some(self.state.user_queue.remove(0));
            self.state.position = TrackDuration::ZERO;
            return;
        }
        self.state.current_user_track = None;
        let Some(current) = self.state.queue_index else {
            return;
        };
        if current + 1 < self.state.queue.len() {
            self.state.queue_index = Some(current + 1);
        } else if self.state.repeat == RepeatMode::Off {
            return;
        } else {
            self.state.queue_index = Some(0);
        }
        self.state.position = TrackDuration::ZERO;
    }

    /// A user-queue track playing never gets "played again": previous instead returns
    /// to the context track it interrupted, without moving further back into it.
    pub(crate) fn previous(&mut self) {
        if self.state.current_user_track.take().is_some() {
            self.state.position = TrackDuration::ZERO;
            return;
        }
        let Some(current) = self.state.queue_index else {
            return;
        };
        if current > 0 {
            self.state.queue_index = Some(current - 1);
        } else if self.state.repeat != RepeatMode::Off && !self.state.queue.is_empty() {
            self.state.queue_index = Some(self.state.queue.len() - 1);
        }
        self.state.position = TrackDuration::ZERO;
    }

    pub(crate) fn set_shuffle(&mut self, mode: ShuffleMode) {
        if mode == self.state.shuffle {
            return;
        }
        let was_on = self.state.shuffle.is_on();
        self.state.shuffle = mode;
        match (was_on, mode.is_on()) {
            (_, false) => self.shuffle_off(),
            (false, true) => self.shuffle_on(),
            (true, true) => self.reshuffle(),
        }
    }

    /// A new order for what is still to come, leaving the current track playing — the
    /// same rule the real queue follows, so the pending tracks already played in this
    /// cycle stay played.
    pub(crate) fn reshuffle(&mut self) {
        if !self.state.shuffle.is_on() {
            return;
        }
        let Some(current) = self.state.queue_index else {
            return;
        };
        let after = self
            .state
            .queue
            .get(current)
            .map(|track| track.artist_id.clone());
        let pending = self
            .state
            .queue
            .split_off((current + 1).min(self.state.queue.len()));
        self.state.queue.extend(shuffle_order(
            &pending,
            self.state.shuffle,
            SEED,
            after.as_ref(),
        ));
    }

    fn shuffle_on(&mut self) {
        *self.unshuffled = Some(self.state.queue.clone());
        let Some(playing) = self
            .state
            .queue_index
            .and_then(|index| self.state.queue.get(index))
            .map(|track| track.id.clone())
        else {
            return;
        };
        self.state.queue =
            shuffle_order_from(&self.state.queue, self.state.shuffle, SEED, &playing);
        self.state.queue_index = Some(0);
    }

    fn shuffle_off(&mut self) {
        self.state.shuffle = ShuffleMode::Off;
        let Some(unshuffled) = self.unshuffled.take() else {
            return;
        };
        // The context track to re-find — never the user-queue track that might
        // actually be playing, which would not appear in `unshuffled` at all.
        let playing = self
            .state
            .queue_index
            .and_then(|index| self.state.queue.get(index))
            .map(|track| track.id.clone());
        self.state.queue = unshuffled;
        self.state.queue_index = playing
            .and_then(|id| self.state.queue.iter().position(|track| track.id == id))
            .or_else(|| (!self.state.queue.is_empty()).then_some(0));
    }
}

/// One fixed seed for the whole fake, so a screenshot of a shuffled queue is the same
/// every run. The real player seeds from its clock (`playback::queue_ops::seed`).
const SEED: u64 = 0x9e37_79b9_7f4a_7c15;
