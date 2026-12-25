use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, Sender, channel};

use app_core::{ListenTracker, PlayContext, PlayerState, Quality, ResolvedStream, TrackDuration};

use crate::cache_promotion::CachePromotion;
use crate::queue::Queue;

/// Everything `EnginePlayer`'s `Player` methods and its engine-event thread both need to
/// read or mutate, behind one `Mutex` (mirrors `app_fakes::FakePlayer`'s `Inner`, just
/// with the extra bookkeeping a real gapless/prefetching/play-reporting player needs).
#[derive(Default)]
pub(crate) struct Inner {
    pub(crate) state: PlayerState,
    pub(crate) queue: Queue,
    pub(crate) context: PlayContext,
    pub(crate) context_title: Option<String>,
    pub(crate) listen_tracker: Option<ListenTracker>,
    /// The quality/codec of the track currently loaded, as resolved (not yet confirmed
    /// by a `FormatChanged`) — combined with the last known sample rate/bit depth to
    /// build `PlayerState.stream` (see `events.rs`).
    pub(crate) current_quality_codec: Option<(Quality, String)>,
    pub(crate) current_format: Option<(u32, Option<u32>)>,
    /// Set when a `QueueNext` has been sent for `queue`'s next track, with the resolved
    /// stream cached so the quality/codec is known the moment `TrackStarted` confirms the
    /// engine actually continued onto it.
    pub(crate) pending_next: Option<ResolvedStream>,
    /// True exactly when a `TrackEnded` is expected to be followed by the engine's own
    /// gapless `TrackStarted` (a `QueueNext` for that boundary succeeded) rather than a
    /// stop this player needs to react to itself.
    pub(crate) expecting_gapless_continue: bool,
    /// The queue index a prefetch attempt has already been made for (success or
    /// failure), so a resolve that fails is not retried on every subsequent position
    /// tick — cleared whenever the current track actually changes.
    pub(crate) prefetch_attempted_for_index: Option<usize>,
    pub(crate) consecutive_failures: u32,
    /// Set by `Player::restore_queue`: the queue is on screen but no stream has been
    /// resolved for it yet, so the first `play()` has to do that before transporting.
    /// Cleared by `load::resolve_and_load`, i.e. wherever a track actually reaches the
    /// engine, so no caller has to remember to.
    pub(crate) needs_load: bool,
    /// The position last credited to `listen_tracker`, so only genuine forward playback
    /// (never a seek's jump, never paused time) is credited.
    pub(crate) last_credit_position: Option<TrackDuration>,
    /// The local track cache's promotion tracker for the track currently playing
    /// (D17/phase 22b), restarted at every `TrackStarted` exactly like `listen_tracker`
    /// — `None` whenever the cache is off, the track is itself a cache hit (already
    /// complete, nothing to promote), or no `TrackStarted` has confirmed one yet.
    pub(crate) cache_promotion: Option<CachePromotion>,
    /// The flag `cache_promotion` will flip, staged here between `load.rs` building the
    /// source (immediate load, or `QueueNext`'s prefetch) and the `TrackStarted` that
    /// confirms which track it was for — mirrors `pending_next`'s own staging, and for
    /// the same reason: a load that gets superseded before it is ever confirmed current
    /// must not end up crediting playback time against the wrong track.
    pub(crate) pending_cache_keep: Option<Arc<AtomicBool>>,
    /// Set while an autoplay fetch (phase 25/D18) for the queue's current end is
    /// running, so a second `TrackStarted` cannot start a second one for the same end —
    /// cleared when that fetch's background step finishes, success or failure, and
    /// whenever a new context is loaded (`load_queue`/`restore_queue`), since a fetch
    /// started for the queue that is being replaced no longer means anything.
    pub(crate) autoplay_fetch_in_flight: bool,
    subscribers: Vec<Sender<PlayerState>>,
}

#[derive(Default)]
pub(crate) struct StateHub {
    inner: Mutex<Inner>,
}

impl StateHub {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    pub(crate) fn snapshot(&self) -> PlayerState {
        self.lock().state.clone()
    }

    pub(crate) fn subscribe(&self) -> Receiver<PlayerState> {
        let (sender, receiver) = channel();
        self.lock().subscribers.push(sender);
        receiver
    }

    pub(crate) fn read<R>(&self, f: impl FnOnce(&Inner) -> R) -> R {
        f(&self.lock())
    }

    /// Mutates `Inner` and broadcasts the resulting `PlayerState` snapshot to every
    /// subscriber, dropping any whose receiver has gone away. Always re-syncs
    /// `state.queue`/`state.queue_index`/`state.user_queue`/`state.shuffle`/
    /// `state.repeat` from `queue` and `state.context`/`state.context_title` from
    /// `context`/`context_title` first, so nothing that mutates the internal `Queue` or
    /// the context (`load_queue`, `next`, `previous`, the queue edits in `queue_ops`,
    /// the event thread's gapless/failed-track advances) has to remember to do it
    /// itself.
    pub(crate) fn mutate<R>(&self, f: impl FnOnce(&mut Inner) -> R) -> R {
        let mut inner = self.lock();
        let result = f(&mut inner);
        inner.state.queue = inner.queue.tracks().to_vec();
        inner.state.queue_origins = inner.queue.origins().to_vec();
        inner.state.queue_index = inner.queue.index();
        inner.state.user_queue = inner.queue.user_queue().to_vec();
        inner.state.current_user_track = inner.queue.current_user_track().cloned();
        inner.state.shuffle = inner.queue.shuffle();
        inner.state.repeat = inner.queue.repeat();
        inner.state.context = inner.context.clone();
        inner.state.context_title = inner.context_title.clone();
        let snapshot = inner.state.clone();
        inner
            .subscribers
            .retain(|sender| sender.send(snapshot.clone()).is_ok());
        result
    }
}
