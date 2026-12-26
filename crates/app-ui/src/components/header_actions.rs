//! The accent "Play" and "Shuffle" buttons on an album/playlist/artist header (D-10,
//! style guide section 09) — one place so all three headers look and behave alike.

use app_core::{PlayContext, ShuffleMode, Track};
use gpui::assets::IconName;
use gpui::{Context, IntoElement, SharedString, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::components::icon::icon;
use crate::player_bar_state::PlayerBarAction;
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

impl AppShell {
    /// Plays `tracks` from the top — the same `play_track_now` a track row's own click
    /// uses, so Next/Previous walk this same list exactly as clicking its first row
    /// would. The caller leaves this out entirely for an empty list (an empty album
    /// cannot play, and the fix only asks for a header that can).
    pub(crate) fn header_play_button(
        &mut self,
        theme: &Theme,
        id: &str,
        tracks: Vec<Track>,
        context: PlayContext,
        context_title: String,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id(SharedString::from(format!("{id}-play")))
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap_small)
            .px(theme.gap)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .bg(theme.accent)
            .text_color(theme.accent_text)
            .hover(|button| button.bg(theme.border_focus))
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.play_track_now(
                    tracks.clone(),
                    0,
                    context.clone(),
                    context_title.clone(),
                    cx,
                );
            }))
            .child(icon(IconName::Play, theme.icon_size, theme.accent_text))
            .child("Play")
            .type_body_strong()
    }

    /// Loads the same list `header_play_button` would, then immediately shuffles it —
    /// matching a click on the transport's own Shuffle button, which reorders whatever
    /// is already loaded rather than owning a second, header-only notion of shuffling.
    pub(crate) fn header_shuffle_button(
        &mut self,
        theme: &Theme,
        id: &str,
        tracks: Vec<Track>,
        context: PlayContext,
        context_title: String,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id(SharedString::from(format!("{id}-shuffle")))
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap_small)
            .px(theme.gap)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .text_color(theme.text)
            .hover(|button| button.bg(theme.surface_hover))
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.play_track_now(
                    tracks.clone(),
                    0,
                    context.clone(),
                    context_title.clone(),
                    cx,
                );
                this.dispatch_player_action(PlayerBarAction::SetShuffle(ShuffleMode::Tracks), cx);
            }))
            .child(icon(IconName::Shuffle, theme.icon_size, theme.text))
            .child("Shuffle")
    }
}
