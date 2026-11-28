use gpui::{
    AnyView, App, Context, IntoElement, Render, SharedString, Styled, Window, div, prelude::*,
};

use crate::theme::Theme;

/// A plain single-line tooltip showing `text` in full — for a label truncated with an
/// ellipsis elsewhere (the sidebar's playlist names).
struct SimpleTooltip {
    text: SharedString,
}

impl Render for SimpleTooltip {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        div()
            .px(theme.gap_small)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .bg(theme.surface_active)
            .border_1()
            .border_color(theme.border)
            .text_color(theme.text)
            .child(self.text.clone())
    }
}

/// Builds the closure `Styled::tooltip` wants: a plain one-line box with `text` in full.
pub(crate) fn simple_tooltip(
    text: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |_window, cx| cx.new(|_| SimpleTooltip { text: text.clone() }).into()
}
