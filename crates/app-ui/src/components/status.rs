use gpui::{
    AnyElement, App, ClickEvent, IntoElement, SharedString, Styled, Window, div, prelude::*, px,
};

use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

/// A detail page's frame for a route whose `content_area` no longer scrolls for it
/// (the playlist/album pages' virtualized track list brings its own scroll instead —
/// see `components::track_list::virtual_list`): a fixed back-button row above `body`,
/// which fills the rest of the page and handles its own scrolling, or simply does not
/// need to when it is a one-line loading/empty/error state.
pub fn detail_page_frame<E: IntoElement>(
    theme: &Theme,
    back: E,
    body: AnyElement,
) -> impl IntoElement + use<E> {
    div()
        .flex()
        .flex_col()
        .size_full()
        .min_h(px(0.0))
        .px(theme.page_padding)
        .child(div().pt(theme.page_padding).pb(theme.gap).child(back))
        .child(div().flex_1().min_h(px(0.0)).child(body))
}

/// The line shown while a `Loadable` is `NotRequested`/`Loading`.
pub fn loading_line(theme: &Theme) -> impl IntoElement + use<> {
    div().text_color(theme.text_muted).child("Loading…")
}

/// A small status line for "a fresher load is already running, but what is on screen
/// is still worth keeping" (D15) — unlike `loading_line`, which replaces the page,
/// this sits above results that stay exactly where they were.
pub fn searching_line(theme: &Theme) -> impl IntoElement + use<> {
    div()
        .text_color(theme.text_muted)
        .type_caption()
        .child("Searching…")
}

/// The line shown for a `Loadable::Ready` with nothing in it.
/// Takes anything string-like rather than a `&'static str`: the My Activity page's
/// "Nothing played in November 2026." is built per month, and every existing caller's
/// literal still converts for free.
pub fn empty_line(theme: &Theme, text: impl Into<SharedString>) -> impl IntoElement {
    div().text_color(theme.text_muted).child(text.into())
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
        // Without this, a flex column's default cross-axis stretch makes the button
        // (and the line above it) as wide as whatever page padding leaves it — "Retry"
        // stretching across the page like a text field (D41).
        .items_start()
        .gap(theme.gap_small)
        .child(error_line(theme, message))
        .child(retry_button(theme, id, on_click))
}
