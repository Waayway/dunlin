use app_core::RepeatMode;
use gpui::assets::IconName;
use gpui::{Context, IntoElement, SharedString, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::components::icon::icon;
use crate::player_bar_state::{PlayerBarAction, PlayerBarViewModel};
use crate::theme::Theme;

impl AppShell {
    /// The bar's centre zone: shuffle, prev, play/pause (the largest control), next,
    /// repeat. An `auto`-width group between the left/right `flex_1` zones, so it stays
    /// visually centred in the bar regardless of how much either side holds.
    pub(crate) fn player_bar_transport(
        &mut self,
        theme: &Theme,
        vm: &PlayerBarViewModel,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (shuffle, repeat) = (vm.shuffle, vm.repeat);
        let (shuffle_icon, repeat_icon) = (vm.shuffle_icon(), vm.repeat_icon());
        let playing = vm.is_playing;
        // D26: with nothing loaded there is nothing for any of these to transport, so
        // they go inert rather than firing a `Player` call that can only error.
        let disabled = !vm.has_track;
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap)
            .child(self.mode_icon_button(
                theme,
                "shuffle",
                shuffle_icon,
                shuffle.label(),
                shuffle.is_on(),
                disabled,
                PlayerBarAction::CycleShuffle,
                cx,
            ))
            .child(self.transport_icon_button(
                theme,
                "prev",
                IconName::SkipBack,
                "Previous",
                disabled,
                PlayerBarAction::Previous,
                cx,
            ))
            .child(self.play_pause_button(theme, playing, disabled, cx))
            .child(self.transport_icon_button(
                theme,
                "next",
                IconName::SkipForward,
                "Next",
                disabled,
                PlayerBarAction::Next,
                cx,
            ))
            .child(self.mode_icon_button(
                theme,
                "repeat",
                repeat_icon,
                repeat.label(),
                repeat != RepeatMode::Off,
                disabled,
                PlayerBarAction::CycleRepeat,
                cx,
            ))
    }

    /// The large filled play/pause circle — the bar's single largest control, per
    /// every reference app looked at in `docs/research/player-bar.md`.
    fn play_pause_button(
        &mut self,
        theme: &Theme,
        playing: bool,
        disabled: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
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
            .bg(theme.accent)
            .opacity(if disabled { 0.5 } else { 1.0 })
            .when(!disabled, |button| {
                button
                    .cursor_pointer()
                    .hover(|row| row.bg(theme.border_focus))
                    .on_click(cx.listener(|this, _event, _window, cx| {
                        this.dispatch_player_action(PlayerBarAction::TogglePlayPause, cx);
                    }))
            })
            .child(icon(name, theme.icon_size_large, theme.accent_text))
            .tooltip(crate::components::tooltip::simple_tooltip(label))
    }

    /// Prev/next: plain icon buttons, no active state.
    #[allow(clippy::too_many_arguments)]
    fn transport_icon_button(
        &mut self,
        theme: &Theme,
        id: &'static str,
        name: IconName,
        label: &'static str,
        disabled: bool,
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
            .text_color(theme.text)
            .opacity(if disabled { 0.5 } else { 1.0 })
            .when(!disabled, |button| {
                button
                    .cursor_pointer()
                    .hover(|row| row.bg(theme.surface_hover))
                    .on_click(cx.listener(move |this, _event, _window, cx| {
                        this.dispatch_player_action(action, cx);
                    }))
            })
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
        disabled: bool,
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
            .opacity(if disabled { 0.5 } else { 1.0 })
            .when(!disabled, |button| {
                button
                    .cursor_pointer()
                    .hover(|row| row.bg(theme.surface_hover))
                    .on_click(cx.listener(move |this, _event, _window, cx| {
                        this.dispatch_player_action(action, cx);
                    }))
            })
            .child(icon(name, theme.icon_size, color))
            .tooltip(crate::components::tooltip::simple_tooltip(label))
    }
}
