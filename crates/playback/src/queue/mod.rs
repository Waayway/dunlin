mod shuffle;
#[cfg(test)]
mod tests;

use app_core::{RepeatMode, Track};

/// Pure queue/index bookkeeping: the play order, which entry is current, the repeat
/// mode and whether the order is shuffled. Everything here is synchronous and
/// side-effect free — `EnginePlayer` (through `queue_ops`) is what turns an edit into
/// engine commands, including redoing a now-stale gapless prefetch.
#[derive(Debug, Clone, Default)]
pub(crate) struct Queue {
    /// The play order: shuffled while `unshuffled` is `Some`, as loaded otherwise.
    tracks: Vec<Track>,
    /// `Some` exactly when `tracks` is non-empty.
    index: Option<usize>,
    /// The order `tracks` had before shuffle was turned on — `Some` exactly while
    /// shuffle is on, so turning it off restores it.
    unshuffled: Option<Vec<Track>>,
    repeat: RepeatMode,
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

    /// Replaces the contents, keeping the repeat mode and the shuffle setting (a new
    /// album started while shuffle is on is itself shuffled, rather than silently
    /// turning shuffle off). `seed` only matters when shuffle is on.
    pub(crate) fn load(&mut self, tracks: Vec<Track>, start_index: usize, seed: u64) {
        let was_shuffled = self.unshuffled.is_some();
        self.unshuffled = None;
        self.index = (!tracks.is_empty()).then(|| start_index.min(tracks.len() - 1));
        self.tracks = tracks;
        if was_shuffled {
            self.turn_shuffle_on(seed);
        }
    }

    pub(crate) fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    pub(crate) fn index(&self) -> Option<usize> {
        self.index
    }

    pub(crate) fn current(&self) -> Option<&Track> {
        self.index.and_then(|i| self.tracks.get(i))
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

    /// The track the queue moves to on its own when the current one ends — which is
    /// also the track worth prefetching for a gapless boundary.
    pub(crate) fn peek_next(&self) -> Option<&Track> {
        self.tracks.get(self.auto_next_index()?)
    }

    /// Advances as the end of a track would: `RepeatMode::One` stays on the same entry,
    /// `All` wraps past the end, `Off` stops (index untouched, `None` returned).
    pub(crate) fn advance(&mut self) -> Option<&Track> {
        self.index = Some(self.auto_next_index()?);
        self.current()
    }

    /// Advances as an explicit "next track" press would. `RepeatMode::One` is ignored
    /// here on purpose: someone pressing next wants a different track, not a replay.
    pub(crate) fn skip_next(&mut self) -> Option<&Track> {
        self.index = Some(self.skip_next_index()?);
        self.current()
    }

    /// Moves to the previous track, wrapping to the last one when repeat is on and
    /// returning `None` (index untouched) at the first track when it is off.
    pub(crate) fn move_to_previous(&mut self) -> Option<&Track> {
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

    /// Inserts `tracks` right after the current entry. Returns whether the queue was
    /// empty beforehand, i.e. whether the caller has to start playing the new current
    /// track itself.
    pub(crate) fn enqueue_next(&mut self, tracks: Vec<Track>) -> bool {
        if tracks.is_empty() {
            return false;
        }
        match self.index {
            Some(index) => {
                self.insert_at(index + 1, tracks);
                false
            }
            None => {
                self.insert_at(0, tracks);
                self.index = Some(0);
                true
            }
        }
    }

    /// Appends `tracks`. Same return value as [`Self::enqueue_next`].
    pub(crate) fn enqueue_last(&mut self, tracks: Vec<Track>) -> bool {
        if tracks.is_empty() {
            return false;
        }
        let at = self.tracks.len();
        self.insert_at(at, tracks);
        if self.index.is_none() {
            self.index = Some(0);
            return true;
        }
        false
    }

    /// Removes the entry at `index` (out of range: a no-op). Returns whether the track
    /// that was playing is the one that went away, so the caller knows it has to load
    /// whatever is now current (or stop, when the queue is empty).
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
            return index == current;
        }
        if index < current {
            self.index = Some(current - 1);
            false
        } else if index == current {
            // The index keeps its value, which now points at the track that followed
            // the removed one — clamped when the removed one was last.
            self.index = Some(current.min(self.tracks.len() - 1));
            true
        } else {
            false
        }
    }

    /// Moves the entry at `from` to `to`, keeping the index on the same track. The
    /// unshuffled order is left alone: reordering a shuffled queue is a change to that
    /// shuffle, not to the order the queue was loaded in.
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

    /// Drops everything after the current track, which keeps playing.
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

    /// Makes the entry at `index` current (out of range: a no-op, `None`).
    pub(crate) fn jump_to(&mut self, index: usize) -> Option<&Track> {
        if index >= self.tracks.len() {
            return None;
        }
        self.index = Some(index);
        self.current()
    }

    /// Turns shuffle on (the current track moves to the front, the rest is permuted) or
    /// off (the loaded order comes back, with the index following the current track).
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
        let current_id = self.current().map(|track| track.id.clone());
        self.tracks = unshuffled;
        self.index = current_id
            .and_then(|id| self.tracks.iter().position(|track| track.id == id))
            .or_else(|| (!self.tracks.is_empty()).then_some(0));
    }

    fn insert_at(&mut self, at: usize, tracks: Vec<Track>) {
        if let Some(unshuffled) = &mut self.unshuffled {
            unshuffled.extend(tracks.iter().cloned());
        }
        let at = at.min(self.tracks.len());
        self.tracks.splice(at..at, tracks);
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
