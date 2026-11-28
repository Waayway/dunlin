//! The Integrations section of the settings page: one row per integration, each with its
//! own toggle, its live status line and — for the two accounts — the controls that set it
//! up.
//!
//! The toggles write `Settings::integrations`, which the `dunlin` binary follows, so a
//! change starts or stops that one integration at once. Everything else (the status
//! lines, the token check, Last.fm's authorisation) goes through
//! `app_core::IntegrationsControl`, so this file holds no HTTP, no keyring and no D-Bus.

mod lastfm;
mod listenbrainz;
mod status_line;

use std::time::SystemTime;

use app_core::{IntegrationKind, IntegrationReport};
use gpui::{AnyElement, Context, IntoElement, Styled, div, prelude::*};
use integration_config::IntegrationsConfig;

use crate::app::AppShell;
use crate::theme::Theme;

use super::controls::toggle_row;
use super::{section, setting_row};
use status_line::{Tone, queue_line, status_line};

/// One integration's row: what it is, and where its `enabled` flag lives.
struct Integration {
    kind: IntegrationKind,
    label: &'static str,
    hint: &'static str,
    get: fn(&IntegrationsConfig) -> bool,
    set: fn(&mut IntegrationsConfig, bool),
}

const INTEGRATIONS: [Integration; 4] = [
    Integration {
        kind: IntegrationKind::Mpris,
        label: "Desktop media controls (MPRIS)",
        hint: "Media keys and the desktop's own now-playing widget.",
        get: |config| config.mpris.enabled,
        set: |config, on| config.mpris.enabled = on,
    },
    Integration {
        kind: IntegrationKind::ListenBrainz,
        label: "ListenBrainz scrobbling",
        hint: "Submits what you listen to, with a user token from listenbrainz.org.",
        get: |config| config.listenbrainz.enabled,
        set: |config, on| config.listenbrainz.enabled = on,
    },
    Integration {
        kind: IntegrationKind::Lastfm,
        label: "Last.fm scrobbling",
        hint: "Submits what you listen to, after a one-off authorisation in the browser.",
        get: |config| config.lastfm.enabled,
        set: |config, on| config.lastfm.enabled = on,
    },
    Integration {
        kind: IntegrationKind::Discord,
        label: "Discord rich presence",
        hint: "Shows the current track on your Discord profile.",
        get: |config| config.presence.enabled,
        set: |config, on| config.presence.enabled = on,
    },
];

impl AppShell {
    pub(crate) fn settings_integrations(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let config = self.settings.current().integrations;
        let reports = self.integration_reports.clone();
        let now = SystemTime::now();

        let mut rows: Vec<AnyElement> = Vec::new();
        for integration in &INTEGRATIONS {
            let on = (integration.get)(&config);
            let set = integration.set;
            let report = reports
                .iter()
                .find(|report| report.kind == integration.kind)
                .cloned()
                .unwrap_or_else(|| {
                    IntegrationReport::new(integration.kind, app_core::IntegrationHealth::Disabled)
                });

            let mut control = div()
                .flex()
                .flex_col()
                .items_start()
                .gap(theme.gap_small)
                .child(toggle_row(
                    theme,
                    format!("integration-{}", integration.kind.label()),
                    on,
                    cx.listener(move |shell, _event, _window, cx| {
                        shell.edit_settings(|settings| set(&mut settings.integrations, !on), cx);
                    }),
                ));

            // Nothing below the toggle while the integration is off: the pill already
            // says "Off", so a status line under it would repeat the word, and the setup
            // controls would ask the user to configure something that is not running.
            if on {
                control = control.child(status_text(theme, &report));
                if let Some(line) = queue_line(&report, now) {
                    control = control.child(div().text_color(theme.text_muted).child(line));
                }
                for extra in self.integration_controls(integration.kind, &report, theme, cx) {
                    control = control.child(extra);
                }
            }
            // The outcome of the last action stays visible either way — "Token removed."
            // is worth reading after the row it belongs to has been switched off.
            if let Some(notice) = self.integration_notice_for(integration.kind) {
                control = control.child(div().text_color(theme.accent).child(notice));
            }

            rows.push(setting_row(
                theme,
                integration.label,
                Some(integration.hint.into()),
                control.into_any_element(),
            ));
        }
        section(theme, "Integrations", rows)
    }

    /// The per-service controls under a row: the two account integrations have them, MPRIS
    /// and Discord need nothing but their toggle (their setup is the session bus and an
    /// environment variable, neither of which this page can change).
    fn integration_controls(
        &mut self,
        kind: IntegrationKind,
        report: &IntegrationReport,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        match kind {
            IntegrationKind::ListenBrainz => self.listenbrainz_controls(report, theme, cx),
            IntegrationKind::Lastfm => self.lastfm_controls(report, theme, cx),
            IntegrationKind::Mpris | IntegrationKind::Discord => Vec::new(),
        }
    }

    /// The message from the last action on this row, if any.
    fn integration_notice_for(&self, kind: IntegrationKind) -> Option<String> {
        self.integration_notice
            .as_ref()
            .filter(|(notice_kind, _)| *notice_kind == kind)
            .map(|(_, message)| message.clone())
    }
}

/// The status sentence, coloured by how bad it is.
fn status_text(theme: &Theme, report: &IntegrationReport) -> AnyElement {
    let (text, tone) = status_line(report);
    let colour = match tone {
        Tone::Normal => theme.text,
        Tone::Muted => theme.text_muted,
        Tone::Bad => theme.danger,
    };
    div().text_color(colour).child(text).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_integration_reads_and_writes_its_own_flag() {
        for integration in &INTEGRATIONS {
            let mut config = IntegrationsConfig::default();
            for other in &INTEGRATIONS {
                (other.set)(&mut config, false);
            }
            assert!(!(integration.get)(&config), "{}", integration.kind.label());
            (integration.set)(&mut config, true);
            assert!((integration.get)(&config), "{}", integration.kind.label());

            let on = INTEGRATIONS
                .iter()
                .filter(|other| (other.get)(&config))
                .count();
            assert_eq!(
                on,
                1,
                "{} flipped more than its own flag",
                integration.kind.label()
            );
        }
    }

    #[test]
    fn the_rows_are_in_the_same_order_as_the_reports() {
        for (row, kind) in INTEGRATIONS.iter().zip(IntegrationKind::ALL) {
            assert_eq!(row.kind, kind);
        }
    }

    #[test]
    fn every_row_says_what_it_is_for() {
        for integration in &INTEGRATIONS {
            assert!(!integration.hint.is_empty(), "{}", integration.kind.label());
            assert!(
                !integration.label.is_empty(),
                "{}",
                integration.kind.label()
            );
        }
    }
}
