use app_core::LoginState;
use gpui::assets::IconName;
use gpui::component::input::Input;
use gpui::{ClipboardItem, Context, IntoElement, SharedString, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::components::icon::icon;
use crate::login_action::LoginAction;
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

impl AppShell {
    pub(crate) fn render_login(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let state = self.services.session.state();
        let body = match state {
            LoginState::LoggedOut => self.login_choices(theme, cx).into_any_element(),
            LoginState::AwaitingBrowser { url } => self
                .login_awaiting_browser(theme, &url, cx)
                .into_any_element(),
            LoginState::AwaitingDeviceCode { url, user_code } => self
                .login_awaiting_device_code(theme, &url, &user_code, cx)
                .into_any_element(),
            LoginState::Failed { reason } => {
                self.login_failed(theme, &reason, cx).into_any_element()
            }
            LoginState::LoggedIn { .. } => div().into_any_element(),
        };

        div()
            .size_full()
            .font(crate::theme::root_font())
            .line_height(crate::theme::type_scale::ROOT.line_height)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .bg(theme.background)
            .text_color(theme.text)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(theme.gap)
                    .w(gpui::px(420.0))
                    // D-38: a mark (a generic bird — Dunlin is a shorebird, not custom
                    // artwork) plus the wordmark at Display size, centred, where the
                    // screen used to open on nothing bigger than body text.
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme.gap_small)
                            .child(icon(IconName::Bird, theme.icon_size_large, theme.accent))
                            .child(
                                div()
                                    .text_color(theme.text)
                                    .type_display()
                                    .child(crate::brand::APP_NAME),
                            ),
                    )
                    .child(body),
            )
    }

    fn login_choices(&mut self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_col()
            .w_full()
            .gap(theme.gap)
            .child(self.login_choice(
                theme,
                "sign-in-device",
                "Sign in with TIDAL",
                "Recommended",
                true,
                LoginAction::SignInDevice,
                cx,
            ))
            .child(self.login_choice(
                theme,
                "sign-in-browser",
                "Sign in in the browser",
                "For hi-res quality: sign in in the browser, then paste the address back.",
                false,
                LoginAction::SignInBrowser,
                cx,
            ))
    }

    /// A login button with its own caption underneath, centred as one column — the
    /// caption is what explains *why* you would pick this one over the other, so the
    /// button label itself can stay a plain instruction (D-38: "Hi-res sign-in (paste a
    /// link)" used to carry that explanation, in jargon, on the button itself).
    #[allow(clippy::too_many_arguments)]
    fn login_choice(
        &mut self,
        theme: &Theme,
        id: &'static str,
        label: &'static str,
        caption: &'static str,
        primary: bool,
        action: LoginAction,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(theme.gap_small)
            .child(self.login_button(theme, id, label, primary, action, cx))
            .child(
                div()
                    .w_full()
                    .text_center()
                    .text_color(theme.text_muted)
                    .type_caption()
                    .child(caption),
            )
    }

    fn login_awaiting_browser(
        &mut self,
        theme: &Theme,
        url: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_col()
            .w_full()
            .gap(theme.gap_small)
            .child(
                div()
                    .text_color(theme.text_muted)
                    .child("Waiting for you to finish in the browser…"),
            )
            .child(
                div()
                    .text_color(theme.text_muted)
                    .child(format!("If nothing opened, visit: {url}")),
            )
            .child(
                div()
                    .text_color(theme.text_muted)
                    .mt(theme.gap)
                    .child("Finished? Paste the page's URL here:"),
            )
            // Enter in this box submits the URL: `ShellInputs` wires its `PressEnter`
            // to `LoginAction::SubmitRedirectUrl`, the same action "Continue" fires.
            .child(Input::new(&self.inputs.login_redirect))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme.gap_small)
                    .child(self.login_button(
                        theme,
                        "submit-redirect-url",
                        "Continue",
                        true,
                        LoginAction::SubmitRedirectUrl,
                        cx,
                    ))
                    .child(self.login_button(
                        theme,
                        "cancel-login",
                        "Cancel",
                        false,
                        LoginAction::CancelLogin,
                        cx,
                    )),
            )
    }

    fn login_awaiting_device_code(
        &mut self,
        theme: &Theme,
        url: &str,
        user_code: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let code = user_code.to_string();
        div()
            .flex()
            .flex_col()
            .w_full()
            .gap(theme.gap_small)
            .child(
                div()
                    .text_color(theme.text_muted)
                    .child(format!("Visit {url} and enter this code:")),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme.gap_small)
                    .child(
                        div()
                            .px(theme.gap)
                            .py(theme.gap_small)
                            .rounded(theme.radius_small)
                            .bg(theme.surface)
                            .border_1()
                            .border_color(theme.border)
                            .text_color(theme.text)
                            .child(user_code.to_string()),
                    )
                    .child(
                        div()
                            .id("copy-code")
                            .px(theme.gap_small)
                            .py(theme.gap_small)
                            .rounded(theme.radius_small)
                            .bg(theme.surface_active)
                            .text_color(theme.text)
                            .cursor_pointer()
                            .hover(|row| row.bg(theme.surface_hover))
                            .on_click(cx.listener(move |_this, _event, _window, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(code.clone()));
                            }))
                            .child("Copy"),
                    ),
            )
            .child(
                div()
                    .text_color(theme.text_muted)
                    .mt(theme.gap)
                    .child("Waiting for approval…"),
            )
            .child(self.login_button(
                theme,
                "cancel-login",
                "Cancel",
                false,
                LoginAction::CancelLogin,
                cx,
            ))
    }

    fn login_failed(
        &mut self,
        theme: &Theme,
        reason: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_col()
            .w_full()
            .gap(theme.gap_small)
            .child(
                div()
                    .text_color(theme.danger)
                    .child(format!("Sign-in failed: {reason}")),
            )
            .child(self.login_button(
                theme,
                "retry-login",
                "Retry",
                true,
                LoginAction::RetryLogin,
                cx,
            ))
    }

    fn login_button(
        &mut self,
        theme: &Theme,
        id: &'static str,
        label: &'static str,
        primary: bool,
        action: LoginAction,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id(SharedString::from(id))
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .px(theme.gap)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .when(primary, |row| {
                row.bg(theme.accent).text_color(theme.accent_text)
            })
            .when(!primary, |row| {
                row.bg(theme.surface_active)
                    .text_color(theme.text)
                    .hover(|row| row.bg(theme.surface_hover))
            })
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.dispatch_login_action(action.clone(), cx);
            }))
            .child(label)
    }
}
