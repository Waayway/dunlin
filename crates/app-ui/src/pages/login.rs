use app_core::LoginState;
use gpui::{
    ClipboardItem, Context, IntoElement, KeyDownEvent, SharedString, Styled, Window, div,
    prelude::*,
};

use crate::app::AppShell;
use crate::login_action::LoginAction;
use crate::theme::Theme;

impl AppShell {
    pub(crate) fn render_login(
        &mut self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let state = self.services.session.state();
        let body = match state {
            LoginState::LoggedOut => self.login_choices(theme, cx).into_any_element(),
            LoginState::AwaitingBrowser { url } => self
                .login_awaiting_browser(theme, window, &url, cx)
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
                    .gap(theme.gap)
                    .w(gpui::px(420.0))
                    .child(div().text_color(theme.text).child("dunlin"))
                    .child(body),
            )
    }

    fn login_choices(&mut self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_col()
            .gap(theme.gap_small)
            .child(self.login_button(
                theme,
                "sign-in-device",
                "Sign in with TIDAL",
                true,
                LoginAction::SignInDevice,
                cx,
            ))
            .child(self.login_button(
                theme,
                "sign-in-browser",
                "Hi-res sign-in (paste a link)",
                false,
                LoginAction::SignInBrowser,
                cx,
            ))
    }

    fn login_awaiting_browser(
        &mut self,
        theme: &Theme,
        window: &Window,
        url: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_col()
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
            .child(self.redirect_url_input(theme, window, cx))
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

    fn redirect_url_input(
        &mut self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let has_text = !self.login_redirect_input.is_empty();
        let display = if has_text {
            format!("{}▏", self.login_redirect_input)
        } else {
            "https://…".to_string()
        };
        let focused = self.login_redirect_focus.is_focused(window);
        div()
            .id("redirect-url-input")
            .track_focus(&self.login_redirect_focus)
            .w_full()
            .px(theme.gap)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .bg(theme.surface)
            .border_1()
            .border_color(if focused {
                theme.border_focus
            } else {
                theme.border
            })
            .text_color(if has_text {
                theme.text
            } else {
                theme.text_muted
            })
            .on_click(cx.listener(|this, _event, window, cx| {
                this.login_redirect_focus.focus(window, cx);
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                let clipboard = crate::paste::is_paste(&event.keystroke)
                    .then(|| cx.read_from_clipboard().and_then(|item| item.text()))
                    .flatten();
                this.handle_redirect_url_key(event, clipboard);
                cx.stop_propagation();
                cx.notify();
            }))
            .child(display)
    }
}
