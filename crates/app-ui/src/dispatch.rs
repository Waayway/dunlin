use app_core::{BoxFuture, PlayContext, Track, TrackDuration};
use gpui::Context;

use crate::app::AppShell;
use crate::player_bar_state::{self, PlayerBarAction, PlayerIntent};
use crate::queue_action::{self, QueueAction, QueueIntent, UserQueueAction, UserQueueIntent};
use crate::seek_drag_state::{self, SeekDragAction, SeekDragIntent};

/// Every user action that ends in a `Player` call. They all share one shape: reduce the
/// action against the player's current state (the pure reducers in `player_bar_state` and
/// `queue_action`), then run the resulting call as a background step — never
/// `pollster::block_on` on the UI thread.
impl AppShell {
    /// Dispatches a player bar intent through `services.background`, the same mechanism
    /// `load`/`dispatch_login_action` use — never `pollster::block_on` on the UI thread.
    /// The outer `async move` block owns `player` (an `Arc<dyn Player>`), which is what
    /// lets the inner `player.play()`-style calls (each a `BoxFuture<'_, _>` borrowing
    /// `&player`) still produce a `'static` step: the borrow never escapes this block.
    pub(crate) fn dispatch_player_action(
        &mut self,
        action: PlayerBarAction,
        cx: &mut Context<Self>,
    ) {
        let intent = player_bar_state::reduce(&self.services.player.state(), action);
        // A play the user asked for themselves rescues a sleep timer that is already
        // fading out (`sleep_state.rs`). Checked on the *intent*, so the fade's own
        // `SetVolume` dispatches below cannot cancel the fade that produced them.
        if intent == PlayerIntent::Play {
            self.sleep_timer_manual_play(cx);
        }
        let player = self.services.player.clone();
        let step: BoxFuture<'static, ()> = Box::pin(async move {
            let _ = match intent {
                PlayerIntent::Play => player.play().await,
                PlayerIntent::Pause => player.pause().await,
                PlayerIntent::Next => player.next().await,
                PlayerIntent::Previous => player.previous().await,
                PlayerIntent::SetVolume(volume) => player.set_volume(volume).await,
                PlayerIntent::SetShuffle(mode) => player.set_shuffle(mode).await,
                PlayerIntent::Reshuffle => player.reshuffle().await,
                PlayerIntent::SetRepeat(repeat) => player.set_repeat(repeat).await,
                PlayerIntent::Seek(position) => player.seek(position).await,
                PlayerIntent::SetSpeed(speed) => player.set_speed(speed).await,
            };
        });
        self.run_background_steps(vec![step], cx);
    }

    /// The queue page's own edits, through the same non-blocking path. The pure
    /// `queue_action::reduce` decides whether the action can go anywhere at all (edges,
    /// stale indices), so nothing here has to re-check the queue.
    pub(crate) fn dispatch_queue_action(&mut self, action: QueueAction, cx: &mut Context<Self>) {
        let state = self.services.player.state();
        let Some(intent) = queue_action::reduce(action, state.queue_index, state.queue.len())
        else {
            return;
        };
        let player = self.services.player.clone();
        let step: BoxFuture<'static, ()> = Box::pin(async move {
            let _ = match intent {
                QueueIntent::Remove(index) => player.remove_from_queue(index).await,
                QueueIntent::Move { from, to } => player.move_in_queue(from, to).await,
                QueueIntent::ClearAfterCurrent => player.clear_queue_after_current().await,
                QueueIntent::Jump(index) => player.jump_to(index).await,
            };
        });
        self.run_background_steps(vec![step], cx);
    }

    /// The user-queue section's own edits (remove/move/clear), same shape as
    /// `dispatch_queue_action` but against the simpler `reduce_user_queue` edges.
    pub(crate) fn dispatch_user_queue_action(
        &mut self,
        action: UserQueueAction,
        cx: &mut Context<Self>,
    ) {
        let len = self.services.player.state().user_queue.len();
        let Some(intent) = queue_action::reduce_user_queue(action, len) else {
            return;
        };
        let player = self.services.player.clone();
        let step: BoxFuture<'static, ()> = Box::pin(async move {
            let _ = match intent {
                UserQueueIntent::Remove(index) => player.remove_from_user_queue(index).await,
                UserQueueIntent::Move { from, to } => player.move_in_user_queue(from, to).await,
                UserQueueIntent::Clear => player.clear_user_queue().await,
                UserQueueIntent::Jump(index) => player.jump_to_user_queue(index).await,
            };
        });
        self.run_background_steps(vec![step], cx);
    }

    /// "Play next" / "Add to queue" from a context menu, through the same path.
    pub(crate) fn dispatch_enqueue(
        &mut self,
        tracks: Vec<Track>,
        next: bool,
        cx: &mut Context<Self>,
    ) {
        self.player_error_dismissed = None;
        let player = self.services.player.clone();
        let step: BoxFuture<'static, ()> = Box::pin(async move {
            let _ = if next {
                player.enqueue_next(tracks).await
            } else {
                player.enqueue_last(tracks).await
            };
        });
        self.run_background_steps(vec![step], cx);
    }

    /// Clicking a queue row: start playing that entry.
    pub(crate) fn dispatch_queue_jump(&mut self, index: usize, cx: &mut Context<Self>) {
        self.player_error_dismissed = None;
        self.dispatch_queue_action(QueueAction::Jump(index), cx);
    }

    /// Clicking a row in the "Next in queue" (user queue) section.
    pub(crate) fn dispatch_user_queue_jump(&mut self, index: usize, cx: &mut Context<Self>) {
        self.player_error_dismissed = None;
        self.dispatch_user_queue_action(UserQueueAction::Jump(index), cx);
    }

    /// The seek bar's click/drag handler: `fraction` (0.0 to 1.0) is converted to a
    /// position against the *current* track's duration here (the pure
    /// `player_bar_state::reduce` has no notion of a track to seek within).
    pub(crate) fn dispatch_seek(&mut self, fraction: f32, cx: &mut Context<Self>) {
        let state = self.services.player.state();
        let Some(track) = state.current_track() else {
            return;
        };
        let position = TrackDuration::from_secs(
            (track.duration.as_secs() as f64 * fraction.clamp(0.0, 1.0) as f64) as u64,
        );
        let player = self.services.player.clone();
        let step: BoxFuture<'static, ()> = Box::pin(async move {
            let _ = player.seek(position).await;
        });
        self.run_background_steps(vec![step], cx);
    }

    /// Seeks to an exact position — a synced lyric line's timestamp, clicked in the
    /// lyrics panel. Unlike `dispatch_seek` there is no fraction to convert: the line
    /// already knows where in the track it belongs.
    pub(crate) fn dispatch_seek_to(&mut self, position: TrackDuration, cx: &mut Context<Self>) {
        let player = self.services.player.clone();
        let step: BoxFuture<'static, ()> = Box::pin(async move {
            let _ = player.seek(position).await;
        });
        self.run_background_steps(vec![step], cx);
    }

    /// D-13: a mouse-down or a mouse-move on (or dragged off) the seek bar — either way
    /// this only moves the local preview `seek_row.rs` renders instead of the player's
    /// own position; see `seek_drag_state`'s doc for why a real seek must wait for
    /// `release_seek_drag`.
    pub(crate) fn move_seek_drag(&mut self, fraction: f32, cx: &mut Context<Self>) {
        let (drag, _) = seek_drag_state::reduce(self.seek_drag, SeekDragAction::Move(fraction));
        self.seek_drag = drag;
        cx.notify();
    }

    /// Mouse-up, fired by the window-wide listener in `app.rs` (the pointer routinely
    /// ends up off the bar's own thin rail mid-drag): the one point a real seek happens,
    /// to wherever the drag last previewed. A mouse-up with no drag in progress is a
    /// no-op (`seek_drag_state::reduce` already guards this).
    pub(crate) fn release_seek_drag(&mut self, cx: &mut Context<Self>) {
        let (drag, intent) = seek_drag_state::reduce(self.seek_drag, SeekDragAction::Release);
        self.seek_drag = drag;
        match intent {
            Some(SeekDragIntent::Seek(fraction)) => self.dispatch_seek(fraction, cx),
            None => cx.notify(),
        }
    }

    /// Hides the player bar's current error line until a different error (or none)
    /// replaces it.
    pub(crate) fn dismiss_player_error(&mut self, cx: &mut Context<Self>) {
        self.player_error_dismissed = self.services.player.state().error;
        cx.notify();
    }

    pub(crate) fn play_track_now(
        &mut self,
        tracks: Vec<Track>,
        index: usize,
        context: PlayContext,
        context_title: impl Into<String>,
        cx: &mut Context<Self>,
    ) {
        self.player_error_dismissed = None;
        let context_title = context_title.into();
        let player = self.services.player.clone();
        let step: BoxFuture<'static, ()> = Box::pin(async move {
            let _ = player
                .load_queue(tracks, index, context, context_title)
                .await;
            let _ = player.play().await;
        });
        self.run_background_steps(vec![step], cx);
    }

    /// Runs `steps` in order on `services.background` (a real runtime in real mode,
    /// immediate on fakes), notifying after each one so the screen updates as soon as it
    /// can. The shared tail of every dispatch above and of `dispatch_login_action`.
    pub(crate) fn run_background_steps(
        &mut self,
        steps: Vec<BoxFuture<'static, ()>>,
        cx: &mut Context<Self>,
    ) {
        let runtime = self.services.background.clone();
        cx.spawn(async move |this, cx| {
            for step in steps {
                runtime.run(step).await;
                if this.update(cx, |_this, cx| cx.notify()).is_err() {
                    return;
                }
            }
        })
        .detach();
    }
}
