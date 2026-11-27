use gpui::{App, ClickEvent, IntoElement, SharedString, Styled, Window, div, prelude::*};

use crate::theme::Theme;

/// The line shown while a `Loadable` is `NotRequested`/`Loading`.
pub fn loading_line(theme: &Theme) -> impl IntoElement + use<> {
    div().text_color(theme.text_muted).child("Loading…")
}

/// The line shown for a `Loadable::Ready` with nothing in it.
pub fn empty_line(theme: &Theme, text: &'static str) -> impl IntoElement + use<> {
    div().text_color(theme.text_muted).child(text)
}

fn error_line(theme: &Theme, message: &str) -> impl IntoElement + use<> {
    div()
        .text_color(theme.danger)
        .child(format!("Error: {message}"))
}

fn retry_button<F>(theme: &Theme, id: &'static str, on_click: F) -> impl IntoElement + use<F>
where
    F: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    div()
        .id(SharedString::from(id))
        .px(theme.gap)
        .py(theme.gap_small)
        .rounded(theme.radius_small)
        .cursor_pointer()
        .bg(theme.surface_active)
        .text_color(theme.text)
        .hover(|row| row.bg(theme.surface_hover))
        .on_click(on_click)
        .child("Retry")
}

/// An error line plus a Retry link, shown for a `Loadable::Failed`.
pub fn retry_block<F>(
    theme: &Theme,
    message: &str,
    id: &'static str,
    on_click: F,
) -> impl IntoElement + use<F>
where
    F: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    div()
        .flex()
        .flex_col()
        .gap(theme.gap_small)
        .child(error_line(theme, message))
        .child(retry_button(theme, id, on_click))
}
