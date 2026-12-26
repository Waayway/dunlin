use gpui::{Context, IntoElement, SharedString, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

impl AppShell {
    /// One segment of a segmented control: a rust fill on the active segment, grey on
    /// hover, otherwise a plain pill — the one shared look History and My Collection's
    /// tab rows both build from now, so they cannot drift apart again (D37).
    pub(crate) fn segmented_tab<Id, Label, OnClick>(
        &mut self,
        theme: &Theme,
        id: Id,
        label: Label,
        active: bool,
        cx: &mut Context<Self>,
        on_click: OnClick,
    ) -> impl IntoElement + use<Id, Label, OnClick>
    where
        Id: Into<SharedString>,
        Label: Into<SharedString>,
        OnClick: Fn(&mut Self, &mut Context<Self>) + 'static,
    {
        div()
            .id(id.into())
            .px(theme.gap)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .bg(if active {
                theme.accent
            } else {
                theme.surface_active
            })
            .text_color(if active {
                theme.accent_text
            } else {
                theme.text
            })
            // Only when it is not the selected segment: hovering an active one would
            // swap the accent background for the hover grey and leave `accent_text`
            // (near-black in the dark theme) on it, which is unreadable.
            .when(!active, |row| row.hover(|row| row.bg(theme.surface_hover)))
            .type_body()
            .on_click(cx.listener(move |this, _event, _window, cx| on_click(this, cx)))
            .child(label.into())
    }
}
