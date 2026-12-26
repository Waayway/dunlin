use app_core::LoginState;
use gpui::{AnyElement, Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::theme::Theme;

use super::{button, section, setting_row};

impl AppShell {
    /// Who is signed in, and the one way out (D-5): moved here from the sidebar, where
    /// a one-click "Sign out" sat right next to "Settings" with no confirmation. `None`
    /// while signed out — the login screen is the only page shown then, so this section
    /// never renders.
    pub(crate) fn settings_account(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let user = match self.services.session.state() {
            LoginState::LoggedIn { user } => user,
            _ => return None,
        };
        let rows: Vec<AnyElement> = vec![
            div()
                .text_color(theme.text)
                .child(format!("Signed in as {user}"))
                .into_any_element(),
            setting_row(
                theme,
                "Sign out",
                Some(
                    "Removes the tracks saved for offline listening on this computer \
                     and clears the queue. Your TIDAL account is not affected."
                        .into(),
                ),
                button(
                    theme,
                    "settings-sign-out",
                    "Sign out…",
                    cx.listener(|shell, _event, _window, cx| {
                        shell.ask_sign_out(cx);
                    }),
                ),
            ),
        ];
        Some(section(theme, "Account", rows))
    }
}
