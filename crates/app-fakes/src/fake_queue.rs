use app_core::{PlayerState, RepeatMode, Track, TrackDuration};

/// The queue edits `FakePlayer` offers, as plain functions over a `PlayerState` plus
/// the order it had before shuffle was turned on. `playback`'s real `Queue` cannot be
/// reused here (that crate already dev-depends on this one, so depending back would be
/// a cycle), so this mirrors its rules — current track first when shuffling, the loaded
/// order restored when unshuffling, the index following the track that is playing —
/// in the few lines the fake needs.
pub(crate) struct Edit<'a> {
    pub(crate) state: &'a mut PlayerState,
    /// `Some` exactly while shuffle is on.
    pub(crate) unshuffled: &'a mut Option<Vec<Track>>,
}

impl Edit<'_> {
    pub(crate) fn load(&mut self, tracks: Vec<Track>, start_index: usize) {
        let shuffled = self.unshuffled.is_some();
        *self.unshuffled = None;
        self.state.queue_index = (!tracks.is_empty()).then(|| start_index.min(tracks.len() - 1));
        self.state.queue = tracks;
        self.state.position = TrackDuration::ZERO;
        if shuffled {
            self.shuffle_on();
        }
    }

    pub(crate) fn enqueue_next(&mut self, tracks: Vec<Track>) {
        if tracks.is_empty() {
            return;
        }
        match self.state.queue_index {
            Some(index) => self.insert_at(index + 1, tracks),
            None => {
                self.insert_at(0, tracks);
                self.state.queue_index = Some(0);
            }
        }
    }

    pub(crate) fn enqueue_last(&mut self, tracks: Vec<Track>) {
        if tracks.is_empty() {
            return;
        }
        let at = self.state.queue.len();
        self.insert_at(at, tracks);
        if self.state.queue_index.is_none() {
            self.state.queue_index = Some(0);
        }
    }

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
            self.state.position = TrackDuration::ZERO;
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

    pub(crate) fn jump_to(&mut self, index: usize) {
        if index < self.state.queue.len() {
            self.state.queue_index = Some(index);
            self.state.position = TrackDuration::ZERO;
        }
    }

    /// Advances as an explicit skip would: `RepeatMode::One` is ignored (a skip should
    /// reach a different track), the end wraps whenever repeat is on at all.
    pub(crate) fn skip_next(&mut self) {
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

    pub(crate) fn previous(&mut self) {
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

    pub(crate) fn set_shuffle(&mut self, enabled: bool) {
        if enabled == self.unshuffled.is_some() {
            return;
        }
        if enabled {
            self.shuffle_on();
        } else {
            self.shuffle_off();
        }
        self.state.shuffle = self.unshuffled.is_some();
    }

    fn shuffle_on(&mut self) {
        *self.unshuffled = Some(self.state.queue.clone());
        self.state.shuffle = true;
        let Some(current) = self.state.queue_index else {
            return;
        };
        let playing = self.state.queue.remove(current);
        shuffle(&mut self.state.queue);
        self.state.queue.insert(0, playing);
        self.state.queue_index = Some(0);
    }

    fn shuffle_off(&mut self) {
        let Some(unshuffled) = self.unshuffled.take() else {
            return;
        };
        let playing = self.state.current_track().map(|track| track.id.clone());
        self.state.queue = unshuffled;
        self.state.queue_index = playing
            .and_then(|id| self.state.queue.iter().position(|track| track.id == id))
            .or_else(|| (!self.state.queue.is_empty()).then_some(0));
    }

    fn insert_at(&mut self, at: usize, tracks: Vec<Track>) {
        if let Some(unshuffled) = self.unshuffled.as_mut() {
            unshuffled.extend(tracks.iter().cloned());
        }
        let at = at.min(self.state.queue.len());
        self.state.queue.splice(at..at, tracks);
    }
}

/// A fixed-seed Fisher-Yates, so the fake's shuffle is a real permutation (every track
/// once) and screenshots of it stay reproducible.
fn shuffle(items: &mut [Track]) {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    for i in (1..items.len()).rev() {
        seed ^= seed >> 12;
        seed ^= seed << 25;
        seed ^= seed >> 27;
        let draw = seed.wrapping_mul(0x2545_f491_4f6c_dd1d);
        items.swap(i, (draw % (i as u64 + 1)) as usize);
    }
}
