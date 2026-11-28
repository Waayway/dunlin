use std::sync::Arc;

use app_settings::SettingsHub;
use futures_util::StreamExt;
use gpui::Context;

use crate::app::AppShell;

/// Bridges `SettingsHub::subscribe()` (a plain `std::sync::mpsc::Receiver`, same shape
/// as `Player::subscribe`) into gpui's async world, so a change made anywhere — the
/// settings page, or a future second window — repaints this shell.
///
/// Exactly the same thread-plus-async-channel shape as `player_watch::spawn`, because it
/// is the same problem: a blocking `recv` that must not happen on the UI thread. The
/// settings page's own edits already repaint synchronously; this is what makes a change
/// from anywhere else arrive too.
pub(crate) fn spawn(settings: &Arc<SettingsHub>, cx: &mut Context<AppShell>) {
    let receiver = settings.subscribe();
    let (tx, mut rx) = futures_channel::mpsc::unbounded();
    std::thread::spawn(move || {
        while let Ok(settings) = receiver.recv() {
            if tx.unbounded_send(settings).is_err() {
                break;
            }
        }
    });

    cx.spawn(async move |this, cx| {
        while let Some(settings) = rx.next().await {
            if this
                .update(cx, |shell, cx| {
                    shell.apply_settings(&settings, cx);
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
