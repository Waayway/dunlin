use gpui::{AnyElement, IntoElement, SharedString, Styled, div, prelude::*};

use crate::theme::Theme;

/// A titled card. Every section of the settings page is one of these, so they all line
/// up and a new section is one call rather than a copied block of styling.
pub(crate) fn section(
    theme: &Theme,
    title: impl Into<SharedString>,
    rows: Vec<AnyElement>,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme.gap_small)
        .p(theme.padding)
        .rounded(theme.radius)
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border)
        .child(div().text_color(theme.text).child(title.into()))
        .children(rows)
        .into_any_element()
}

/// A label on the left, a control on the right, and an optional explanation under the
/// label — the shape every row on this page has.
pub(crate) fn setting_row(
    theme: &Theme,
    label: impl Into<SharedString>,
    hint: Option<SharedString>,
    control: AnyElement,
) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_start()
        .justify_between()
        .gap(theme.gap)
        .py(theme.gap_small)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme.gap_small)
                .child(div().text_color(theme.text).child(label.into()))
                .children(hint.map(|hint| div().text_color(theme.text_muted).child(hint))),
        )
        .child(control)
        .into_any_element()
}

/// One choice of a radio group: a filled pill when selected, an outlined one when not.
/// `on_click` is a plain gpui listener, so the caller decides what the choice means.
pub(crate) fn radio_row(
    theme: &Theme,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    selected: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id.into())
        .px(theme.gap)
        .py(theme.gap_small)
        .rounded(theme.radius_small)
        .cursor_pointer()
        .border_1()
        .border_color(if selected { theme.accent } else { theme.border })
        .bg(if selected {
            theme.accent
        } else {
            theme.surface
        })
        .text_color(if selected {
            theme.accent_text
        } else {
            theme.text
        })
        .hover(|row| row.bg(theme.surface_hover))
        .on_click(on_click)
        .child(label.into())
        .into_any_element()
}

/// An on/off control. Shown as a labelled pill rather than a drawn switch: the shell has
/// no switch anywhere else, and this reads the same in both palettes.
pub(crate) fn toggle_row(
    theme: &Theme,
    id: impl Into<SharedString>,
    on: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    radio_row(theme, id, if on { "On" } else { "Off" }, on, on_click)
}

/// A row of radio pills.
pub(crate) fn radio_group(theme: &Theme, choices: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(theme.gap_small)
        .children(choices)
        .into_any_element()
}
