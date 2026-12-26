use std::sync::mpsc::Sender;

use app_core::{
    CatalogFilter, CoreError, LoudnessCache, PlayReporter, PlayerState, QualityPreference,
    RepeatMode, ShuffleMode, StreamResolver, Track,
};
use audio_engine::engine::Command;

use crate::events::finish_current_listen;
use crate::load::{resolve_and_load, resolve_and_queue_next};
use crate::queue::Queue;
use crate::source_deps::SourceDeps;
use crate::state_hub::StateHub;

/// Everything a queue edit needs from `EnginePlayer`, borrowed in one go: each
/// `Player` queue method is then one line there and one short method here, instead of
/// nine more bodies inside an already long `impl Player` block.
pub(crate) struct Ops<'a> {
    pub(crate) hub: &'a StateHub,
    pub(crate) sender: &'a Sender<Command>,
    pub(crate) resolver: &'a dyn StreamResolver,
    pub(crate) loudness: &'a dyn LoudnessCache,
    pub(crate) reporter: &'a dyn PlayReporter,
    pub(crate) preference: QualityPreference,
    pub(crate) deps: SourceDeps<'a>,
    /// The live block/clean/AI-allow rule (D4), applied to tracks entering the user
    /// queue — `load_queue`/`restore_queue` apply the same rule to the context queue
    /// (see `EnginePlayer::playable_from`); between the two, nothing unplayable can
    /// ever reach either queue.
    pub(crate) filter: CatalogFilter,
}

impl Ops<'_> {
    pub(crate) async fn enqueue_next(&self, tracks: Vec<Track>) -> Result<(), CoreError> {
        let tracks = self.filter.playable(tracks);
        let was_empty = self.edit(|queue| queue.enqueue_next(tracks)).await;
        self.start_current_if(was_empty).await
    }

    pub(crate) async fn enqueue_last(&self, tracks: Vec<Track>) -> Result<(), CoreError> {
        let tracks = self.filter.playable(tracks);
        let was_empty = self.edit(|queue| queue.enqueue_last(tracks)).await;
        self.start_current_if(was_empty).await
    }

    pub(crate) async fn remove(&self, index: usize) -> Result<(), CoreError> {
        let dropped_current = self.edit(|queue| queue.remove(index)).await;
        if !dropped_current {
            return Ok(());
        }
        // The track that was playing is gone: finish its listen and pick up whatever
        // took its place, or stop when the queue ran out entirely.
        let track = self.hub.mutate(|inner| {
            let position = inner.state.position;
            finish_current_listen(inner, position, self.reporter);
            inner.expecting_gapless_continue = false;
            inner.pending_next = None;
            inner.prefetch_attempted_for_index = None;
            inner.queue.current().cloned()
        });
        match track {
            Some(track) => self.load(track).await,
            None => {
                // `StateHub::mutate` re-syncs the queue/shuffle/repeat fields from the
                // queue itself afterwards, so the modes survive this reset.
                self.hub
                    .mutate(|inner| inner.state = PlayerState::default());
                self.send(Command::Stop)
            }
        }
    }

    pub(crate) async fn move_in_queue(&self, from: usize, to: usize) -> Result<(), CoreError> {
        self.edit(|queue| queue.move_track(from, to)).await;
        Ok(())
    }

    pub(crate) async fn clear_after_current(&self) -> Result<(), CoreError> {
        self.edit(Queue::clear_after_current).await;
        Ok(())
    }

    pub(crate) async fn jump_to(&self, index: usize) -> Result<(), CoreError> {
        let track = self.hub.mutate(|inner| {
            let track = inner.queue.jump_to(index).cloned();
            if track.is_some() {
                let position = inner.state.position;
                finish_current_listen(inner, position, self.reporter);
                inner.expecting_gapless_continue = false;
                inner.pending_next = None;
                inner.prefetch_attempted_for_index = None;
            }
            track
        });
        match track {
            Some(track) => self.load(track).await,
            None => Ok(()),
        }
    }

    pub(crate) async fn set_shuffle(&self, mode: ShuffleMode) -> Result<(), CoreError> {
        let seed = seed();
        self.edit(|queue| queue.set_shuffle(mode, seed)).await;
        Ok(())
    }

    pub(crate) async fn reshuffle(&self) -> Result<(), CoreError> {
        let seed = seed();
        self.edit(|queue| queue.reshuffle(seed)).await;
        Ok(())
    }

    pub(crate) async fn set_repeat(&self, repeat: RepeatMode) -> Result<(), CoreError> {
        self.edit(|queue| queue.set_repeat(repeat)).await;
        Ok(())
    }

    pub(crate) async fn clear_user_queue(&self) -> Result<(), CoreError> {
        self.edit(Queue::clear_user_queue).await;
        Ok(())
    }

    pub(crate) async fn remove_from_user_queue(&self, index: usize) -> Result<(), CoreError> {
        self.edit(|queue| queue.remove_from_user_queue(index)).await;
        Ok(())
    }

    pub(crate) async fn move_in_user_queue(&self, from: usize, to: usize) -> Result<(), CoreError> {
        self.edit(|queue| queue.move_in_user_queue(from, to)).await;
        Ok(())
    }

    /// Like [`Self::jump_to`], but for the user queue: the entry becomes current right
    /// away (and is removed from it, same as if it had played normally).
    pub(crate) async fn jump_to_user_queue(&self, index: usize) -> Result<(), CoreError> {
        let track = self.hub.mutate(|inner| {
            let track = inner.queue.jump_to_user_queue(index).cloned();
            if track.is_some() {
                let position = inner.state.position;
                finish_current_listen(inner, position, self.reporter);
                inner.expecting_gapless_continue = false;
                inner.pending_next = None;
                inner.prefetch_attempted_for_index = None;
            }
            track
        });
        match track {
            Some(track) => self.load(track).await,
            None => Ok(()),
        }
    }

    /// Applies `edit` to the queue and then redoes the gapless prefetch when the edit
    /// changed which track comes next *after* a `QueueNext` had already been sent for
    /// the old one. The engine holds exactly one pre-opened track, so a fresh
    /// `QueueNext` overwrites — and so cancels — the stale one; when no prefetch has
    /// been sent yet, clearing `prefetch_attempted_for_index` is enough for the next
    /// position tick to pick the right track.
    async fn edit<R>(&self, edit: impl FnOnce(&mut Queue) -> R) -> R {
        let (result, restale) = self.hub.mutate(|inner| {
            let before = inner.queue.peek_next().map(|track| track.id.clone());
            let result = edit(&mut inner.queue);
            let after = inner.queue.peek_next().cloned();
            if before.as_ref() == after.as_ref().map(|track| &track.id) {
                return (result, None);
            }
            inner.prefetch_attempted_for_index = None;
            if inner.expecting_gapless_continue {
                inner.expecting_gapless_continue = false;
                inner.pending_next = None;
                (result, after)
            } else {
                (result, None)
            }
        });

        if let Some(track) = restale
            && let Err(err) = resolve_and_queue_next(
                self.hub,
                self.sender,
                self.resolver,
                self.loudness,
                self.preference,
                &self.deps,
                track,
            )
            .await
        {
            // Same fallback as a first prefetch failing: the current track plays on,
            // and `TrackEnded` loads the next one the non-gapless way.
            tracing::warn!(%err, "could not redo the gapless prefetch after a queue edit");
        }
        result
    }

    /// Starts the queue's current track when `needed` — what an enqueue into an empty
    /// queue asks for, since there is nothing for a later `play()` to resume.
    async fn start_current_if(&self, needed: bool) -> Result<(), CoreError> {
        if !needed {
            return Ok(());
        }
        match self.hub.read(|inner| inner.queue.current().cloned()) {
            Some(track) => self.load(track).await,
            None => Ok(()),
        }
    }

    async fn load(&self, track: Track) -> Result<(), CoreError> {
        resolve_and_load(
            self.hub,
            self.sender,
            self.resolver,
            self.loudness,
            self.preference,
            &self.deps,
            track,
        )
        .await
    }

    fn send(&self, command: Command) -> Result<(), CoreError> {
        self.sender
            .send(command)
            .map_err(|_| CoreError::Unavailable("the playback engine is not running".to_string()))
    }
}

/// A shuffle seed from the clock. Kept out of `Queue` on purpose: the queue takes its
/// seed as an argument so its shuffle is deterministic under test.
pub(crate) fn seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos() as u64)
        .unwrap_or(1)
}
