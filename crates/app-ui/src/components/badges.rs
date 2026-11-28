use gpui::{IntoElement, SharedString, Styled, div, prelude::*};

use crate::components::icon::icon;
use crate::icons::IconName;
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
    let (name, color) = if filled {
        (IconName::HeartFilled, theme.danger)
    } else {
        (IconName::Heart, theme.text_muted)
    };
    icon(name, theme.icon_size, color)
}
