use std::sync::Arc;

use app_core::Player;
use futures_channel::mpsc::UnboundedReceiver;
use futures_util::StreamExt;
use gpui::App;
use integrations::ArtUrlSource;
use integrations::mpris::{apply, plan, track_path};

use super::event::to_mpris_command;
use super::{OsMediaControls, OsMediaError, OsMediaEvent, OsMediaStatus, Publisher};

/// Registers with the OS (macOS today). Every other OS already has MPRIS and reports
/// [`OsMediaStatus::NotApplicable`] without touching anything.
///
/// Never fails loudly: a backend that could not register is logged and reported through
/// the returned status, not a panic or a blocked startup.
pub fn install(player: Arc<dyn Player>, art: Arc<dyn ArtUrlSource>, cx: &mut App) -> OsMediaStatus {
    match start() {
        None => OsMediaStatus::NotApplicable,
        Some(Ok((controls, events))) => {
            tracing::info!("OS media controls registered");
            spawn_event_pump(Arc::clone(&player), events, cx);
            spawn_state_publisher(player, art, controls, cx);
            OsMediaStatus::Registered
        }
        Some(Err(err)) => {
            tracing::warn!(%err, "OS media controls failed to register");
            OsMediaStatus::Failed(err.to_string())
        }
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
fn spawn_event_pump(
    player: Arc<dyn Player>,
    mut events: UnboundedReceiver<OsMediaEvent>,
    cx: &mut App,
) {
    cx.spawn(async move |_cx| {
        while let Some(event) = events.next().await {
            let state = player.state();
            let current_track_path = state.current_track().map(|track| track_path(&track.id));
            let Some(command) = to_mpris_command(event, current_track_path) else {
                continue;
            };
            let actions = plan(&command, &state);
            if let Err(err) = apply(&actions, player.as_ref()).await {
                tracing::warn!(?event, %err, "an OS media command failed");
            }
        }
    })
    .detach();
}

/// `Player::subscribe()` through [`Publisher`] to the OS — the same thread-to-channel
/// shape `app_ui::player_watch` uses: a plain thread does the blocking `recv`, signalling
/// gpui's foreground executor through an async channel so nothing here blocks it.
fn spawn_state_publisher(
    player: Arc<dyn Player>,
    art: Arc<dyn ArtUrlSource>,
    mut controls: Box<dyn OsMediaControls>,
    cx: &mut App,
) {
    let receiver = player.subscribe();
    let (tx, mut rx) = futures_channel::mpsc::unbounded();
    std::thread::spawn(move || {
        while let Ok(state) = receiver.recv() {
            if tx.unbounded_send(state).is_err() {
                break;
            }
        }
    });

    cx.spawn(async move |_cx| {
        let mut publisher = Publisher::new();
        while let Some(state) = rx.next().await {
            publisher.publish(controls.as_mut(), &state, art.as_ref());
        }
    })
    .detach();
}
