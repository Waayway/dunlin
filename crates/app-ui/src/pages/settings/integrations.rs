use gpui::{AnyElement, Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::theme::Theme;

use super::{section, setting_row, toggle_row};

/// One integration's row: what it is, and whether it is on.
struct Integration {
    id: &'static str,
    label: &'static str,
    hint: &'static str,
    /// Reads the flag out of the settings.
    get: fn(&app_settings::IntegrationToggles) -> bool,
    /// Flips the flag.
    set: fn(&mut app_settings::IntegrationToggles, bool),
}

const INTEGRATIONS: [Integration; 4] = [
    Integration {
        id: "integration-mpris",
        label: "Desktop media controls (MPRIS)",
        hint: "Media keys and the desktop's own now-playing widget.",
        get: |toggles| toggles.mpris,
        set: |toggles, on| toggles.mpris = on,
    },
    Integration {
        id: "integration-lastfm",
        label: "Last.fm scrobbling",
        hint: "Needs a Last.fm sign-in; the account step is not here yet.",
        get: |toggles| toggles.lastfm,
        set: |toggles, on| toggles.lastfm = on,
    },
    Integration {
        id: "integration-listenbrainz",
        label: "ListenBrainz scrobbling",
        hint: "Needs a user token; the token field is not here yet.",
        get: |toggles| toggles.listenbrainz,
        set: |toggles, on| toggles.listenbrainz = on,
    },
    Integration {
        id: "integration-discord",
        label: "Discord rich presence",
        hint: "Needs a Discord application id, from the environment for now.",
        get: |toggles| toggles.discord,
        set: |toggles, on| toggles.discord = on,
    },
];

impl AppShell {
    /// The Integrations section. The four flags are real and persisted — they are
    /// `app_settings::IntegrationToggles`, which `integrations::apply_toggles` maps onto
    /// `IntegrationsConfig`'s per-integration `enabled` fields — so turning one off here
    /// really does stop it from starting.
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
        let toggles = self.settings.current().integrations;
        let mut rows: Vec<AnyElement> = Vec::new();
        for integration in &INTEGRATIONS {
            let on = (integration.get)(&toggles);
            let set = integration.set;
            rows.push(setting_row(
                theme,
                integration.label,
                Some(integration.hint.into()),
                toggle_row(
                    theme,
                    integration.id,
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
                .child("Signing in to Last.fm and entering a ListenBrainz token come next; a change here takes effect when the app restarts.")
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
            let mut toggles = app_settings::IntegrationToggles {
                mpris: false,
                lastfm: false,
                listenbrainz: false,
                discord: false,
            };
            assert!(!(integration.get)(&toggles), "{}", integration.id);
            (integration.set)(&mut toggles, true);
            assert!((integration.get)(&toggles), "{}", integration.id);

            // And it changed exactly one flag.
            let on = [
                toggles.mpris,
                toggles.lastfm,
                toggles.listenbrainz,
                toggles.discord,
            ]
            .iter()
            .filter(|flag| **flag)
            .count();
            assert_eq!(on, 1, "{} flipped more than its own flag", integration.id);
        }
    }

    #[test]
    fn every_row_explains_what_is_still_missing_or_what_it_needs() {
        for integration in &INTEGRATIONS {
            assert!(!integration.hint.is_empty(), "{}", integration.id);
            assert!(!integration.label.is_empty(), "{}", integration.id);
        }
    }
}
