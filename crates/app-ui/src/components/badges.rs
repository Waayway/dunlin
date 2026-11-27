use gpui::{IntoElement, SharedString, Styled, div, prelude::*};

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

pub fn quality_badge(theme: &Theme, label: &'static str) -> impl IntoElement + use<> {
    pill(theme, SharedString::from(label))
}

pub fn explicit_badge(theme: &Theme) -> impl IntoElement + use<> {
    pill(theme, SharedString::from("E"))
}
