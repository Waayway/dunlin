use gpui::assets::IconName;
use gpui::component::Icon;
use gpui::{IntoElement, Rgba, SharedString, Styled, div, prelude::*};

use crate::assets::HEART_FILLED_ICON_PATH;
use crate::components::icon::icon;
use crate::components::tooltip::simple_tooltip;
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

/// The small pill used for both the "E" explicit badge and quality labels ("FLAC",
/// "HI-RES", ...), so every badge in the app looks the same.
///
/// `flex_shrink_0`: a pill is a fixed, two-to-six character label, so wherever it shares
/// a row with text that can be truncated (a track row's title line) the text gives way
/// and the pill keeps its size, rather than both being squeezed and the pill clipped.
fn pill(
    theme: &Theme,
    label: SharedString,
    bg: Rgba,
    text_color: Rgba,
) -> impl IntoElement + use<> {
    div()
        .flex_shrink_0()
        .px(theme.gap_small)
        .rounded(theme.radius_small)
        .bg(bg)
        .text_color(text_color)
        .type_label()
        .child(label)
}

pub fn quality_badge(theme: &Theme, label: impl Into<SharedString>) -> impl IntoElement {
    pill(theme, label.into(), theme.surface_active, theme.text_muted)
}

pub fn explicit_badge(theme: &Theme) -> impl IntoElement + use<> {
    pill(
        theme,
        SharedString::from("E"),
        theme.surface_active,
        theme.text_muted,
    )
}

/// TIDAL's "wholly AI-generated" label (see `app_core::Track::ai`/`Album::ai`).
/// `key` must be unique among every `ai_badge` shown at once (a list can show several),
/// since the tooltip needs a stable element id to hang off.
pub fn ai_badge(theme: &Theme, key: impl std::fmt::Display) -> impl IntoElement {
    div()
        .id(SharedString::from(format!("ai-badge-{key}")))
        // Same reason as `pill`'s: never squeezed by the text it sits beside.
        .flex_shrink_0()
        .px(theme.gap_small)
        .rounded(theme.radius_small)
        .bg(theme.ai_badge_bg)
        .text_color(theme.ai_badge_text)
        .type_label()
        .child("AI")
        .tooltip(simple_tooltip("AI-generated (labelled by TIDAL)"))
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
