use app_core::{PlaybackStatus, RepeatMode};
use gpui::assets::IconName;
use gpui::{Context, IntoElement, SharedString, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::components::icon::icon;
use crate::player_bar_state::PlayerBarAction;
use crate::theme::Theme;

impl AppShell {
    /// The bar's centre zone: shuffle, prev, play/pause (the largest control), next,
    /// repeat. An `auto`-width group between the left/right `flex_1` zones, so it stays
    /// visually centred in the bar regardless of how much either side holds.
    pub(crate) fn player_bar_transport(
        &mut self,
        theme: &Theme,
        status: PlaybackStatus,
        shuffle: bool,
        repeat: RepeatMode,
        repeat_icon: IconName,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap)
            .child(self.mode_icon_button(
                theme,
                "shuffle",
                IconName::Shuffle,
                "Shuffle",
                shuffle,
                PlayerBarAction::ToggleShuffle,
                cx,
            ))
            .child(self.transport_icon_button(
                theme,
                "prev",
                IconName::SkipBack,
                "Previous",
                PlayerBarAction::Previous,
                cx,
            ))
            .child(self.play_pause_button(theme, status, cx))
            .child(self.transport_icon_button(
                theme,
                "next",
                IconName::SkipForward,
                "Next",
                PlayerBarAction::Next,
                cx,
            ))
            .child(self.mode_icon_button(
                theme,
                "repeat",
                repeat_icon,
                repeat.label(),
                repeat != RepeatMode::Off,
                PlayerBarAction::CycleRepeat,
                cx,
            ))
    }

    /// The large filled play/pause circle — the bar's single largest control, per
    /// every reference app looked at in `docs/research/player-bar.md`.
    fn play_pause_button(
        &mut self,
        theme: &Theme,
        status: PlaybackStatus,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let playing = status == PlaybackStatus::Playing;
        let (name, label) = if playing {
            (IconName::Pause, "Pause")
        } else {
            (IconName::Play, "Play")
        };
        div()
            .id("play-pause")
            .w(theme.play_button_size)
            .h(theme.play_button_size)
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .bg(theme.accent)
            .hover(|row| row.bg(theme.border_focus))
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.dispatch_player_action(PlayerBarAction::TogglePlayPause, cx);
            }))
            .child(icon(name, theme.icon_size_large, theme.accent_text))
            .tooltip(crate::components::tooltip::simple_tooltip(label))
    }

    /// Prev/next: plain icon buttons, no active state.
    fn transport_icon_button(
        &mut self,
        theme: &Theme,
        id: &'static str,
        name: IconName,
        label: &'static str,
        action: PlayerBarAction,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id(SharedString::from(id))
            .w(theme.icon_button_size)
            .h(theme.icon_button_size)
            .rounded(theme.radius_small)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .text_color(theme.text)
            .hover(|row| row.bg(theme.surface_hover))
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.dispatch_player_action(action, cx);
            }))
            .child(icon(name, theme.icon_size, theme.text))
            .tooltip(crate::components::tooltip::simple_tooltip(label))
    }

    /// Shuffle/repeat: accent-coloured (and accent icon) while active, muted otherwise
    /// — no "Off" text, the colour alone carries the state, per the brief.
    #[allow(clippy::too_many_arguments)]
    fn mode_icon_button(
        &mut self,
        theme: &Theme,
        id: &'static str,
        name: IconName,
        label: &'static str,
        active: bool,
        action: PlayerBarAction,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let color = if active {
            theme.accent
        } else {
            theme.text_muted
        };
        div()
            .id(SharedString::from(id))
            .w(theme.icon_button_size)
            .h(theme.icon_button_size)
            .rounded(theme.radius_small)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|row| row.bg(theme.surface_hover))
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.dispatch_player_action(action, cx);
            }))
            .child(icon(name, theme.icon_size, color))
            .tooltip(crate::components::tooltip::simple_tooltip(label))
    }
}
