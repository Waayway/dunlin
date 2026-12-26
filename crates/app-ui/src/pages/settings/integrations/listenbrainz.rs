use app_core::{IntegrationKind, IntegrationReport};
use gpui::component::input::Input;
use gpui::{AnyElement, Context, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::pages::settings::controls::button;
use crate::theme::Theme;

impl AppShell {
    /// The ListenBrainz account controls: a masked token box, "Check token" (which
    /// validates it with the service and only then saves it) and, once there is one,
    /// "Forget token".
    ///
    /// The box is the kit's `Input` in masked mode: the token is shown as dots, and the
    /// kit refuses Copy and Cut on a masked field on its own, so a saved token cannot be
    /// read back out of the UI; it is never rendered anywhere else either, and the
    /// control layer answers with an account name, never with the token.
    pub(crate) fn listenbrainz_controls(
        &mut self,
        report: &IntegrationReport,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let busy = self.integration_busy == Some(IntegrationKind::ListenBrainz);
        let mut controls = vec![
            div()
                .w(theme.field_width)
                .child(Input::new(&self.inputs.listenbrainz_token))
                .into_any_element(),
        ];

        let mut buttons = div().flex().flex_row().gap(theme.gap_small).child(button(
            theme,
            "listenbrainz-check",
            if busy { "Checking…" } else { "Check token" },
            cx.listener(|shell, _event, _window, cx| {
                shell.check_listenbrainz_token(cx);
            }),
        ));
        if report.connected {
            buttons = buttons.child(button(
                theme,
                "listenbrainz-forget",
                if busy { "Removing…" } else { "Forget token" },
                cx.listener(|shell, _event, _window, cx| {
                    shell.forget_listenbrainz_token(cx);
                }),
            ));
        }
        controls.push(buttons.into_any_element());

        if !report.connected {
            controls.push(
                div()
                    .text_color(theme.text_muted)
                    .child("The token is at listenbrainz.org/settings/ and goes to the keyring, not to the settings file.")
                    .into_any_element(),
            );
        }
        controls
    }
}
