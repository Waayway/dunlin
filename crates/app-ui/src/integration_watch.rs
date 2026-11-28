use app_core::Services;
use futures_util::StreamExt;
use gpui::Context;

use crate::app::AppShell;

/// Bridges `IntegrationsControl::subscribe()` (a blocking `std::sync::mpsc::Receiver`)
/// into gpui's async world, so the settings page updates itself when an integration's
/// status changes without the user doing anything: Discord connecting a few minutes after
/// start-up, a queued scrobble finally going out, a session the service revoked.
///
/// The same thread-plus-async-channel shape as `player_watch` and `settings_watch`,
/// because it is the same problem: a blocking `recv` that must not run on the UI thread.
pub(crate) fn spawn(services: &Services, cx: &mut Context<AppShell>) {
    let receiver = services.integrations.subscribe();
    let (tx, mut rx) = futures_channel::mpsc::unbounded();
    std::thread::spawn(move || {
        while let Ok(reports) = receiver.recv() {
            if tx.unbounded_send(reports).is_err() {
                break;
            }
        }
    });

    cx.spawn(async move |this, cx| {
        while let Some(reports) = rx.next().await {
            if this
                .update(cx, |shell, cx| {
                    shell.integration_reports = reports;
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
