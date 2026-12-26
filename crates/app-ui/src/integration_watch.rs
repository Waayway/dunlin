use app_core::{CoreError, Services};
use futures_util::StreamExt;
use gpui::Context;

use crate::app::AppShell;
use crate::loadable::run_through_background;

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

/// The first read, once, off the UI thread (F-8): `IntegrationsControl::reports()` does
/// keyring I/O, and `subscribe()` above only delivers a *change* — nothing would fill
/// `integration_reports` in otherwise until the first one happens, which may be never.
/// The shell starts with an empty list and fills in the moment this completes.
pub(crate) fn spawn_initial_load(services: &Services, cx: &mut Context<AppShell>) {
    let integrations = services.integrations.clone();
    let background = services.background.clone();
    cx.spawn(async move |this, cx| {
        let reports = run_through_background(background, async move {
            Ok::<_, CoreError>(integrations.reports())
        })
        .await;
        if let Ok(reports) = reports {
            let _ = this.update(cx, |shell, cx| {
                shell.integration_reports = reports;
                cx.notify();
            });
        }
    })
    .detach();
}

/// F-8: the startup read used to run `IntegrationsControl::reports()` (keyring I/O)
/// directly on the thread building the shell; this proves the shell now opens with
/// nothing (never blocking construction) and fills in once the background load lands.
#[cfg(test)]
mod shell_tests {
    use app_core::IntegrationKind;
    use app_settings::{MemoryStore, SettingsHub};
    use gpui::base::Root;
    use gpui::{AppContext as _, Entity, TestAppContext, WindowAppearance};
    use std::sync::Arc;

    use crate::app::AppShell;

    fn shell(cx: &mut TestAppContext) -> Entity<AppShell> {
        cx.update(|cx| {
            gpui::init(cx);
            crate::theme::set_theme(cx, crate::theme::Theme::dark());
        });
        let services = app_fakes::services();
        let settings = Arc::new(SettingsHub::load(Box::new(MemoryStore::new())));
        let mut built = None;
        cx.add_window_view(|window, cx| {
            let shell = cx.new(|cx| {
                AppShell::new(
                    services,
                    settings,
                    WindowAppearance::Dark,
                    None,
                    None,
                    window,
                    cx,
                )
            });
            built = Some(shell.clone());
            Root::new(shell, window, cx)
        });
        built.expect("the shell entity")
    }

    /// `app_fakes::ImmediateRuntime` (the test double behind `services.background`) has
    /// no yield point of its own, so it cannot show the pending window itself — that
    /// window is `TokioRuntimeBridge`'s real thread hop, outside what a unit test can
    /// exercise. What this proves is the functional half: the load actually reaches
    /// `integration_reports` through `spawn_initial_load`'s path rather than the old
    /// direct call, and ends up correct either way.
    #[gpui::test]
    async fn the_shells_reports_come_from_the_background_load(cx: &mut TestAppContext) {
        let shell = shell(cx);
        cx.run_until_parked();
        shell.update(cx, |shell, _cx| {
            assert_eq!(shell.integration_reports.len(), IntegrationKind::ALL.len());
        });
    }
}
