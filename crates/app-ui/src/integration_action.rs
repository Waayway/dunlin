//! What the Integrations section's buttons do.
//!
//! Every one of them goes through `app_core::IntegrationsControl`: the UI knows nothing
//! about HTTP, the keyring or D-Bus, and nothing here ever holds a token for longer than
//! the call that saves it.

use app_core::IntegrationKind;
use gpui::Context;

use crate::app::AppShell;
use crate::inputs::update_in_window;

impl AppShell {
    /// Validates the token in the (masked) box with ListenBrainz and saves it if the
    /// service accepts it. The box is cleared either way, so a token never sits in the UI
    /// after the call: it is in the keyring, and what the row shows is the account name.
    pub(crate) fn check_listenbrainz_token(&mut self, cx: &mut Context<Self>) {
        let token = self.inputs.listenbrainz_token.read(cx).value().to_string();
        let control = self.services.integrations.clone();
        self.integration_busy = Some(IntegrationKind::ListenBrainz);
        self.integration_notice = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = control.save_listenbrainz_token(token).await;
            let _ = this.update(cx, |shell, cx| {
                shell.integration_busy = None;
                let input = shell.inputs.listenbrainz_token.clone();
                update_in_window(cx, |window, cx| {
                    input.update(cx, |input, cx| input.clean(window, cx));
                });
                shell.finish_integration_action(
                    IntegrationKind::ListenBrainz,
                    outcome,
                    |account| format!("Token saved — ListenBrainz knows you as {account}."),
                );
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn forget_listenbrainz_token(&mut self, cx: &mut Context<Self>) {
        let control = self.services.integrations.clone();
        self.integration_busy = Some(IntegrationKind::ListenBrainz);
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = control
                .forget_listenbrainz_token()
                .await
                .map(|()| String::new());
            let _ = this.update(cx, |shell, cx| {
                shell.integration_busy = None;
                shell.finish_integration_action(IntegrationKind::ListenBrainz, outcome, |_| {
                    "Token removed.".to_string()
                });
                shell.refresh_integration_reports(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Last.fm step one: ask for a request token and send the user to the browser.
    pub(crate) fn connect_lastfm(&mut self, cx: &mut Context<Self>) {
        let control = self.services.integrations.clone();
        self.integration_busy = Some(IntegrationKind::Lastfm);
        self.integration_notice = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = control.begin_lastfm_auth().await;
            let _ = this.update(cx, |shell, cx| {
                shell.integration_busy = None;
                match outcome {
                    Ok(url) => {
                        shell.lastfm_authorize_url = Some(url.clone());
                        shell.integration_notice = Some((
                            IntegrationKind::Lastfm,
                            "Allow access in the browser, then press “I have authorized”."
                                .to_string(),
                        ));
                        // The browser is the user's, not ours: gpui hands the URL to the
                        // desktop and we show it as well, in case nothing handles it.
                        cx.open_url(&url);
                    }
                    Err(message) => {
                        shell.integration_notice = Some((IntegrationKind::Lastfm, message));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Last.fm step two: the user says they allowed access, so exchange the request token
    /// for a session key.
    pub(crate) fn complete_lastfm(&mut self, cx: &mut Context<Self>) {
        let control = self.services.integrations.clone();
        self.integration_busy = Some(IntegrationKind::Lastfm);
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = control.complete_lastfm_auth().await;
            let _ = this.update(cx, |shell, cx| {
                shell.integration_busy = None;
                if outcome.is_ok() {
                    shell.lastfm_authorize_url = None;
                }
                shell.finish_integration_action(IntegrationKind::Lastfm, outcome, |account| {
                    format!("Connected to Last.fm as {account}.")
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn disconnect_lastfm(&mut self, cx: &mut Context<Self>) {
        let control = self.services.integrations.clone();
        self.integration_busy = Some(IntegrationKind::Lastfm);
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = control
                .forget_lastfm_session()
                .await
                .map(|()| String::new());
            let _ = this.update(cx, |shell, cx| {
                shell.integration_busy = None;
                shell.lastfm_authorize_url = None;
                shell.finish_integration_action(IntegrationKind::Lastfm, outcome, |_| {
                    "Disconnected from Last.fm.".to_string()
                });
                shell.refresh_integration_reports(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Re-reads the statuses. Called after an action, because an action changes a secret
    /// and the control's reports are built from the keyring as well as from the threads.
    pub(crate) fn refresh_integration_reports(&mut self, cx: &mut Context<Self>) {
        self.integration_reports = self.services.integrations.reports();
        cx.notify();
    }

    /// Turns an action's result into the one line the row shows, and refreshes the
    /// statuses. An error is shown as the service's own words: it is the user's next
    /// instruction ("Last.fm did not accept the authorisation"), not a log line.
    fn finish_integration_action(
        &mut self,
        kind: IntegrationKind,
        outcome: Result<String, String>,
        success: impl FnOnce(&str) -> String,
    ) {
        let message = match &outcome {
            Ok(value) => success(value),
            Err(message) => message.clone(),
        };
        self.integration_notice = Some((kind, message));
        self.integration_reports = self.services.integrations.reports();
    }
}

#[cfg(test)]
mod tests {
    use app_core::{IntegrationHealth, IntegrationReport};

    use super::*;

    /// The notice is keyed by kind, so one row's message cannot appear under another.
    #[test]
    fn a_notice_belongs_to_one_row() {
        let notice = Some((IntegrationKind::Lastfm, "Connected".to_string()));
        assert_eq!(
            notice
                .as_ref()
                .filter(|(kind, _)| *kind == IntegrationKind::ListenBrainz)
                .map(|(_, message)| message.clone()),
            None
        );
        assert_eq!(
            notice
                .as_ref()
                .filter(|(kind, _)| *kind == IntegrationKind::Lastfm)
                .map(|(_, message)| message.clone()),
            Some("Connected".to_string())
        );
    }

    #[test]
    fn a_report_for_a_kind_is_found_by_kind_not_by_position() {
        let reports = [
            IntegrationReport::new(IntegrationKind::Discord, IntegrationHealth::Running),
            IntegrationReport::new(IntegrationKind::Mpris, IntegrationHealth::Failed),
        ];
        let found = reports
            .iter()
            .find(|report| report.kind == IntegrationKind::Mpris)
            .expect("present, second");
        assert_eq!(found.health, IntegrationHealth::Failed);
    }
}

/// F-8: the two "forget" actions used to run synchronously against the keyring on the UI
/// thread; these prove they now go through `integration_busy` like every other
/// integration action and actually complete (an `Inner::call`/`spawn_blocking` future
/// that never got polled would leave `integration_busy` set forever).
///
/// `NoIntegrations` rather than `app_fakes::FakeIntegrations`: a real action on the fake
/// calls its own `announce()` on whatever thread runs it, which wakes the background
/// thread `integration_watch::spawn` always starts — fine in production, but gpui's
/// deterministic test scheduler asserts that nothing touches its channels from a thread
/// it does not know about. `NoIntegrations::subscribe()` drops its sender immediately, so
/// that thread exits before there is anything to wake.
#[cfg(test)]
mod shell_tests {
    use app_core::NoIntegrations;
    use app_settings::{MemoryStore, SettingsHub};
    use gpui::base::Root;
    use gpui::{AppContext as _, Entity, TestAppContext, WindowAppearance};
    use std::sync::Arc;

    use super::*;

    fn shell(cx: &mut TestAppContext) -> Entity<AppShell> {
        cx.update(|cx| {
            gpui::init(cx);
            crate::theme::set_theme(cx, crate::theme::Theme::dark());
        });
        let mut services = app_fakes::services();
        services.integrations = Arc::new(NoIntegrations);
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

    #[gpui::test]
    async fn forgetting_a_listenbrainz_token_is_busy_then_clears(cx: &mut TestAppContext) {
        let shell = shell(cx);

        shell.update(cx, |shell, cx| shell.forget_listenbrainz_token(cx));
        shell.update(cx, |shell, _cx| {
            assert_eq!(shell.integration_busy, Some(IntegrationKind::ListenBrainz));
        });

        cx.run_until_parked();
        shell.update(cx, |shell, _cx| {
            assert_eq!(shell.integration_busy, None);
            assert_eq!(
                shell.integration_notice,
                Some((
                    IntegrationKind::ListenBrainz,
                    NoIntegrations::UNAVAILABLE.to_string()
                ))
            );
        });
    }

    #[gpui::test]
    async fn disconnecting_lastfm_is_busy_then_clears(cx: &mut TestAppContext) {
        let shell = shell(cx);

        shell.update(cx, |shell, cx| shell.disconnect_lastfm(cx));
        shell.update(cx, |shell, _cx| {
            assert_eq!(shell.integration_busy, Some(IntegrationKind::Lastfm));
        });

        cx.run_until_parked();
        shell.update(cx, |shell, _cx| {
            assert_eq!(shell.integration_busy, None);
            assert_eq!(
                shell.integration_notice,
                Some((
                    IntegrationKind::Lastfm,
                    NoIntegrations::UNAVAILABLE.to_string()
                ))
            );
        });
    }
}
