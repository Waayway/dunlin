use gpui::assets::IconName;
use gpui::component::Icon;
use gpui::{IntoElement, Rgba, SharedString, Styled, div, prelude::*};

use crate::assets::HEART_FILLED_ICON_PATH;
use crate::components::icon::icon;
use crate::theme::Theme;

/// The small pill used for both the "E" explicit badge and quality labels ("FLAC",
/// "HI-RES", ...), so every badge in the app looks the same.
fn pill(theme: &Theme, label: SharedString) -> impl IntoElement + use<> {
    div()
        .px(theme.gap_small)
        .rounded(theme.radius_small)
        .bg(theme.surface_active)
        .text_color(theme.text_muted)
        .child(label)
}

pub fn quality_badge(theme: &Theme, label: impl Into<SharedString>) -> impl IntoElement {
    pill(theme, label.into())
}

pub fn explicit_badge(theme: &Theme) -> impl IntoElement + use<> {
    pill(theme, SharedString::from("E"))
}

/// A filled or outline heart icon; the click handling lives on `AppShell` in
/// `components/favorites.rs`, this is just the visual.
pub fn heart_icon(theme: &Theme, filled: bool) -> impl IntoElement + use<> {
    let (source, color): (Icon, Rgba) = if filled {
        (Icon::default().path(HEART_FILLED_ICON_PATH), theme.danger)
    } else {
        (IconName::Heart.into(), theme.text_muted)
    };
    icon(source, theme.icon_size, color)
}
