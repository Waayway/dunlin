use app_core::IntegrationKind;
use gpui::{AnyElement, Context, IntoElement, Styled, div, prelude::*};
use integration_config::IntegrationsConfig;

use crate::app::AppShell;
use crate::theme::Theme;

use super::{section, setting_row, toggle_row};

/// One integration's row: what it is, and whether it is on.
struct Integration {
    kind: IntegrationKind,
    label: &'static str,
    hint: &'static str,
    /// Reads the integration's own `enabled` flag out of the config.
    get: fn(&IntegrationsConfig) -> bool,
    /// Flips it.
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
        hint: "Needs a user token; the token field is not here yet.",
        get: |config| config.listenbrainz.enabled,
        set: |config, on| config.listenbrainz.enabled = on,
    },
    Integration {
        kind: IntegrationKind::Lastfm,
        label: "Last.fm scrobbling",
        hint: "Needs a Last.fm sign-in; the account step is not here yet.",
        get: |config| config.lastfm.enabled,
        set: |config, on| config.lastfm.enabled = on,
    },
    Integration {
        kind: IntegrationKind::Discord,
        label: "Discord rich presence",
        hint: "Needs a Discord application id, from the environment for now.",
        get: |config| config.presence.enabled,
        set: |config, on| config.presence.enabled = on,
    },
];

impl AppShell {
    /// The Integrations section. The four flags are the `enabled` fields of the persisted
    /// `integration_config::IntegrationsConfig`, and the `dunlin` binary follows the
    /// settings hub, so turning one on or off here starts or stops that one integration
    /// without restarting the app.
    ///
    /// What is deliberately missing is the *auth* half: a Last.fm session key and a
    /// ListenBrainz token are secrets and belong in `integrations`' `SecretStore`, so
    /// "Connect Last.fm…" and a token field are the next slice. The hints say so per row
    /// rather than the section claiming to be finished.
    pub(crate) fn settings_integrations(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let config = self.settings.current().integrations;
        let mut rows: Vec<AnyElement> = Vec::new();
        for integration in &INTEGRATIONS {
            let on = (integration.get)(&config);
            let set = integration.set;
            rows.push(setting_row(
                theme,
                integration.label,
                Some(integration.hint.into()),
                toggle_row(
                    theme,
                    format!("integration-{}", integration.kind.label()),
                    on,
                    cx.listener(move |shell, _event, _window, cx| {
                        shell.edit_settings(|settings| set(&mut settings.integrations, !on), cx);
                    }),
                ),
            ));
        }
        rows.push(
            div()
                .text_color(theme.text_muted)
                .child("Signing in to Last.fm and entering a ListenBrainz token come next.")
                .into_any_element(),
        );
        section(theme, "Integrations", rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_integration_reads_and_writes_its_own_flag() {
        for integration in &INTEGRATIONS {
            let mut config = IntegrationsConfig::default();
            // Start from "everything off", whatever the defaults are.
            for other in &INTEGRATIONS {
                (other.set)(&mut config, false);
            }
            assert!(!(integration.get)(&config), "{}", integration.kind.label());
            (integration.set)(&mut config, true);
            assert!((integration.get)(&config), "{}", integration.kind.label());

            // And it changed exactly one flag.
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
    fn the_rows_are_in_the_same_order_as_the_statuses() {
        for (row, kind) in INTEGRATIONS.iter().zip(IntegrationKind::ALL) {
            assert_eq!(row.kind, kind);
        }
    }

    #[test]
    fn every_row_explains_what_is_still_missing_or_what_it_needs() {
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
