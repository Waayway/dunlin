use std::sync::Arc;

use app_core::Services;
use futures_util::StreamExt;
use gpui::Context;

use crate::app::AppShell;

/// Bridges `Player::subscribe()` (a plain `std::sync::mpsc::Receiver`, pushed to from
/// whatever thread the player's engine/transport runs on) into gpui's async world, so
/// position ticks, buffering and errors coming from a real `EnginePlayer` re-render the
/// player bar live without the UI having to poll `Player::state()` itself. A dedicated
/// native thread does the blocking `recv`, signaling gpui through an async channel — the
/// same "a real thread signals completion through a channel so nothing blocks whatever
/// executor polls it" shape `app_fakes::Sim`'s own async sleep already uses, just as a
/// loop instead of a one-shot.
///
/// Every snapshot that arrives is stored as `AppShell::latest_player_state` (F-9): a
/// render that needs player state reads that cache instead of calling `Player::state()`
/// itself, which would deep-clone the whole queue again — several times a second while
/// something plays, and the snapshot already arrived on this very channel.
pub(crate) fn spawn(services: &Services, cx: &mut Context<AppShell>) {
    let receiver = services.player.subscribe();
    let (tx, mut rx) = futures_channel::mpsc::unbounded();
    std::thread::spawn(move || {
        while let Ok(state) = receiver.recv() {
            if tx.unbounded_send(state).is_err() {
                break;
            }
        }
    });

    cx.spawn(async move |this, cx| {
        while let Some(state) = rx.next().await {
            if this
                .update(cx, |shell, cx| {
                    shell.latest_player_state = Arc::new(state);
                    cx.notify();
                })
                .is_err()
            {
                return;
            }
        }
    })
    .detach();
}
