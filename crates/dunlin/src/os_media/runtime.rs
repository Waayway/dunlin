use std::sync::Arc;

use app_core::{Player, PlayerState};
use futures_channel::mpsc::UnboundedReceiver;
use futures_util::stream::{self, Stream, StreamExt};
use gpui::App;
use integrations::ArtUrlSource;
use integrations::mpris::{apply, plan, track_path};

use super::event::to_mpris_command;
use super::{
    LastEventTracker, OsMediaControls, OsMediaError, OsMediaEvent, OsMediaStatus, Publisher,
};

/// Registers with the OS (macOS today). Every other OS already has MPRIS and reports
/// [`OsMediaStatus::NotApplicable`] without touching anything.
///
/// Never fails loudly: a backend that could not register is logged and reported through
/// the returned status, not a panic or a blocked startup. The returned [`LastEventTracker`]
/// is always real (even on an OS that never calls [`LastEventTracker::record`]), so the
/// settings row has one thing to ask regardless of platform.
pub fn install(
    player: Arc<dyn Player>,
    art: Arc<dyn ArtUrlSource>,
    cx: &mut App,
) -> (OsMediaStatus, Arc<LastEventTracker>) {
    let last_event = Arc::new(LastEventTracker::new());
    let status = match start() {
        None => OsMediaStatus::NotApplicable,
        Some(Ok((controls, events))) => {
            tracing::info!(
                backend = "souvlaki 0.9.3",
                thread = ?std::thread::current().id(),
                run_as = %bundle_identity(),
                "OS media controls registered"
            );
            spawn_event_pump(Arc::clone(&player), events, Arc::clone(&last_event), cx);
            spawn_state_publisher(player, art, controls, cx);
            OsMediaStatus::Registered
        }
        Some(Err(err)) => {
            tracing::warn!(%err, "OS media controls failed to register");
            OsMediaStatus::Failed(err.to_string())
        }
    };
    (status, last_event)
}

/// What `install` was run as, for the registration log line — a `.app` bundle launched
/// through `scripts/package-macos.sh`'s output has `/Contents/MacOS/` in its executable
/// path; a plain `cargo run`/`cargo build` binary never does. Apple's own docs are silent
/// on whether `MPRemoteCommandCenter` requires a bundle identity to actually receive
/// hardware media keys (as opposed to merely accepting the registration calls without
/// error); this line is here so a failure that depends on that distinction is visible in
/// the log without needing a Mac to first suspect it. See `docs/macos-build.md`.
fn bundle_identity() -> String {
    match std::env::current_exe() {
        Ok(path) if path.to_string_lossy().contains("/Contents/MacOS/") => {
            "a .app bundle".to_string()
        }
        Ok(_) => "an unbundled binary (cargo run/build, not a .app bundle)".to_string(),
        Err(err) => format!("unknown (could not read the executable's own path: {err})"),
    }
}

type StartResult =
    Result<(Box<dyn OsMediaControls>, UnboundedReceiver<OsMediaEvent>), OsMediaError>;

#[cfg(target_os = "macos")]
fn start() -> Option<StartResult> {
    Some(super::macos::start())
}

#[cfg(not(target_os = "macos"))]
fn start() -> Option<StartResult> {
    None
}

/// OS events become the same player actions the in-app buttons and Linux's MPRIS handler
/// use. Plain `cx.spawn`, not a thread: nothing here blocks (the backend only ever sends
/// through the channel) and `Player`'s own calls are already async.
///
/// Every event that reaches here is logged at INFO, with what it was routed to and its
/// outcome: the whole point is that this line must appear the moment a key press (or a
/// headset button) makes it from the OS into this process at all, so "nothing logged" is
/// itself the first fact the next report needs — it means the OS never reached this far,
/// not that the player action silently failed.
fn spawn_event_pump(
    player: Arc<dyn Player>,
    mut events: UnboundedReceiver<OsMediaEvent>,
    last_event: Arc<LastEventTracker>,
    cx: &mut App,
) {
    cx.spawn(async move |_cx| {
        while let Some(event) = events.next().await {
            last_event.record(event);
            let state = player.state();
            let current_track_path = state.current_track().map(|track| track_path(&track.id));
            let Some(command) = to_mpris_command(event, current_track_path) else {
                tracing::info!(
                    ?event,
                    "OS media event received, routed to: nothing (no current track)"
                );
                continue;
            };
            tracing::info!(?event, ?command, "OS media event received, routed to");
            let actions = plan(&command, &state);
            match apply(&actions, player.as_ref()).await {
                Ok(()) => tracing::debug!(?event, ?command, "OS media event applied"),
                Err(err) => tracing::warn!(?event, ?command, %err, "an OS media command failed"),
            }
        }
    })
    .detach();
}

/// `Player::subscribe()` through [`Publisher`] to the OS — the same thread-to-channel
/// shape `app_ui::player_watch` uses: a plain thread does the blocking `recv`, signalling
/// gpui's foreground executor through an async channel so nothing here blocks it.
///
/// Subscribed before reading [`Player::state`], the same order `integrations::presence`
/// and `integrations::awake` use: a state change landing between the two calls is still
/// seen, on the channel, instead of being missed.
fn spawn_state_publisher(
    player: Arc<dyn Player>,
    art: Arc<dyn ArtUrlSource>,
    mut controls: Box<dyn OsMediaControls>,
    cx: &mut App,
) {
    let receiver = player.subscribe();
    let initial = player.state();
    let (tx, rx) = futures_channel::mpsc::unbounded();
    std::thread::spawn(move || {
        while let Ok(state) = receiver.recv() {
            if tx.unbounded_send(state).is_err() {
                break;
            }
        }
    });

    cx.spawn(async move |_cx| {
        let mut publisher = Publisher::new();
        let mut states = seeded_states(initial, rx);
        while let Some(state) = states.next().await {
            publisher.publish(controls.as_mut(), &state, art.as_ref());
        }
    })
    .detach();
}

/// Puts `player.state()` at the moment of subscribing in front of the live stream, so a
/// change the player made *before* `install` ran (`main.rs`'s startup queue restore, which
/// broadcasts once to whoever had already subscribed) is still published once `install`
/// catches up, rather than sitting unpublished until the next real change — which, at
/// startup, may be "the user presses Play", i.e. never shows up as "nothing is playing".
fn seeded_states(
    initial: PlayerState,
    live: impl Stream<Item = PlayerState>,
) -> impl Stream<Item = PlayerState> {
    stream::iter(std::iter::once(initial)).chain(live)
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::{PlaybackStatus, TrackDuration};

    fn state_at(index: usize, status: PlaybackStatus) -> PlayerState {
        PlayerState {
            queue: app_fakes::build_tracks(),
            queue_index: Some(index),
            status,
            position: TrackDuration::ZERO,
            ..PlayerState::default()
        }
    }

    #[test]
    fn the_state_at_subscribe_time_is_seeded_ahead_of_whatever_the_channel_sends_later() {
        let initial = state_at(0, PlaybackStatus::Paused);
        let live = stream::iter(vec![state_at(0, PlaybackStatus::Playing)]);
        let seeded: Vec<_> = pollster::block_on(seeded_states(initial.clone(), live).collect());
        assert_eq!(seeded, vec![initial, state_at(0, PlaybackStatus::Playing)]);
    }

    #[test]
    fn with_no_live_updates_the_seeded_state_is_still_the_one_published() {
        let initial = state_at(1, PlaybackStatus::Paused);
        let live = stream::iter(Vec::<PlayerState>::new());
        let seeded: Vec<_> = pollster::block_on(seeded_states(initial.clone(), live).collect());
        assert_eq!(seeded, vec![initial]);
    }
}
