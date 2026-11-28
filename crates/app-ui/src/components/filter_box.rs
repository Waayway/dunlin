use gpui::{
    AnyElement, App, FocusHandle, IntoElement, KeyDownEvent, SharedString, Styled, Window, div,
    prelude::*,
};

use crate::theme::Theme;

/// A one-line text box, in the shape the search box on `pages/search.rs` already has:
/// a focusable bordered row showing the text and a caret, or a placeholder when empty.
///
/// **This is the swap point.** A parallel worker is building a real `TextInput`
/// component; when it lands, this function's body is the one place that has to change
/// for every filter box in the app to get it. Nothing outside here knows how the text is
/// drawn or how keys reach it.
pub fn filter_box<F>(
    theme: &Theme,
    id: &'static str,
    text: &str,
    placeholder: &'static str,
    focus: &FocusHandle,
    window: &Window,
    on_key: F,
) -> AnyElement
where
    F: Fn(&KeyDownEvent, Option<String>, &mut Window, &mut App) + 'static,
{
    let has_text = !text.is_empty();
    let display = if has_text {
        format!("{text}▏")
    } else {
        placeholder.to_string()
    };
    let focused = focus.is_focused(window);
    let focus_on_click = focus.clone();
    div()
        .id(SharedString::from(id))
        .track_focus(focus)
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
        .on_click(move |_event, window, cx| {
            focus_on_click.focus(window, cx);
        })
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            // Clipboard reads happen here, next to the key that asked for them, the same
            // way the search box already does it.
            let clipboard = crate::paste::is_paste(&event.keystroke)
                .then(|| cx.read_from_clipboard().and_then(|item| item.text()))
                .flatten();
            on_key(event, clipboard, window, cx);
            cx.stop_propagation();
        })
        .child(display)
        .into_any_element()
}
