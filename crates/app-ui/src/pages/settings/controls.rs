use gpui::{AnyElement, IntoElement, SharedString, Styled, div, prelude::*};

use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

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
        .rounded(theme.radius_md)
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border)
        .child(
            div()
                .text_color(theme.text)
                .type_title2()
                .child(title.into()),
        )
        .children(rows)
        .into_any_element()
}

/// A label, an optional explanation under it, and the control under that — the shape
/// every row on this page has.
///
/// Stacked rather than label-left/control-right on purpose: a radio group of five rate
/// choices is wider than half a 1280px window, and a side-by-side row either pushes it
/// off the right edge or wraps it into a ragged column. Stacking lets the group use the
/// full width and wrap predictably at any window size.
pub(crate) fn setting_row(
    theme: &Theme,
    label: impl Into<SharedString>,
    hint: Option<SharedString>,
    control: AnyElement,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        // Without this a lone control (a toggle, the Clear cache button) stretches to
        // the full width of the card, because a flex column stretches its children by
        // default — a full-width "On" pill reads as a banner, not as a switch.
        .items_start()
        .gap(theme.gap_small)
        .py(theme.gap_small)
        .child(div().text_color(theme.text).type_body().child(label.into()))
        .children(hint.map(|hint| {
            div()
                .text_color(theme.text_muted)
                .type_caption()
                .child(hint)
        }))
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
        // Only an *unselected* pill lightens on hover: hovering a selected one used to
        // replace its accent fill with `surface_hover`, leaving `accent_text` on a near
        // background colour, i.e. unreadable and looking unselected.
        .when(!selected, |row| {
            row.hover(|row| row.bg(theme.surface_hover))
        })
        .type_body()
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

/// A plain push button: the settings page's "Clear cache", "Check token", "Connect".
///
/// One function rather than a hand-rolled `div` per button (which is what the Storage
/// section used to have): the integrations section needs six of them, and a second copy
/// of the padding, radius, cursor and hover rules would drift from the first.
pub(crate) fn button(
    theme: &Theme,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id.into())
        .flex_none()
        .px(theme.gap)
        .py(theme.gap_small)
        .rounded(theme.radius_small)
        .cursor_pointer()
        .bg(theme.surface_active)
        .text_color(theme.text)
        .type_body()
        .hover(|button| button.bg(theme.surface_hover))
        .on_click(on_click)
        .child(label.into())
        .into_any_element()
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
