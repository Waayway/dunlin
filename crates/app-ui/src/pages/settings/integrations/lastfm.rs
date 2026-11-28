use app_core::{IntegrationKind, IntegrationReport};
use gpui::{AnyElement, Context, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::pages::settings::controls::button;
use crate::theme::Theme;

impl AppShell {
    /// Last.fm's desktop authorisation, as three states:
    ///
    /// 1. **no API key in the environment** — nothing to press, so the row says what to
    ///    set and where it is written down;
    /// 2. **not authorised yet** — "Connect", which fetches a request token and opens
    ///    Last.fm in the browser, then "I have authorized", which exchanges it for the
    ///    session key (stored in the keyring);
    /// 3. **authorised** — the account name, and "Disconnect", which deletes the key.
    ///
    /// Two buttons rather than one with a wait: the user has to leave the app, click
    /// "Yes, allow access" and come back, and Last.fm has no callback for a desktop app.
    pub(crate) fn lastfm_controls(
        &mut self,
        report: &IntegrationReport,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if !report.env_ready {
            // The detail line already says "Not configured: set the API key"; this is the
            // where-to-look half.
            return vec![
                div()
                    .text_color(theme.text_muted)
                    .child(
                        "Set DUNLIN_LASTFM_API_KEY and DUNLIN_LASTFM_API_SECRET before \
                         starting Dunlin (see docs/integrations.md).",
                    )
                    .into_any_element(),
            ];
        }

        let busy = self.integration_busy == Some(IntegrationKind::Lastfm);
        if report.connected {
            return vec![button(
                theme,
                "lastfm-disconnect",
                "Disconnect",
                cx.listener(|shell, _event, _window, cx| {
                    shell.disconnect_lastfm(cx);
                }),
            )];
        }

        let mut buttons = div().flex().flex_row().gap(theme.gap_small).child(button(
            theme,
            "lastfm-connect",
            if busy { "Working…" } else { "Connect" },
            cx.listener(|shell, _event, _window, cx| {
                shell.connect_lastfm(cx);
            }),
        ));
        if self.lastfm_authorize_url.is_some() {
            buttons = buttons.child(button(
                theme,
                "lastfm-complete",
                "I have authorized",
                cx.listener(|shell, _event, _window, cx| {
                    shell.complete_lastfm(cx);
                }),
            ));
        }

        let mut controls = vec![buttons.into_any_element()];
        if let Some(url) = self.lastfm_authorize_url.clone() {
            // Shown as well as opened: a headless or sandboxed desktop may have no browser
            // handler, and then the user needs the URL itself.
            controls.push(
                div()
                    .text_color(theme.text_muted)
                    .child(format!(
                        "Allow access at {url}, then press “I have authorized”."
                    ))
                    .into_any_element(),
            );
        }
        controls
    }
}
