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
        while rx.next().await.is_some() {
            if this.update(cx, |_shell, cx| cx.notify()).is_err() {
                return;
            }
        }
    })
    .detach();
}
