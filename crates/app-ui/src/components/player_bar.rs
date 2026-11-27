use app_core::{PlaybackStatus, Player};
use gpui::{Context, IntoElement, SharedString, Styled, div, prelude::*, px, relative};

use crate::app::AppShell;
use crate::components::cover::gradient_cover;
use crate::player_bar_state::{self, PlayerBarAction};
use crate::theme::Theme;

impl AppShell {
    pub(crate) fn render_player_bar(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let state = self.player.state();
        let status = state.status;
        let vm = player_bar_state::view_model(&state);
        let cover_seed = if vm.has_track {
            vm.title.clone()
        } else {
            "placeholder".to_string()
        };

        div()
            .h(theme.player_bar_height)
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap)
            .px(theme.padding)
            .bg(theme.surface)
            .border_t_1()
            .border_color(theme.border)
            .child(
                div()
                    .w(px(56.0))
                    .h(px(56.0))
                    .rounded(theme.radius_small)
                    .bg(gradient_cover(&cover_seed)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w(px(180.0))
                    .child(div().text_color(theme.text).child(vm.title.clone()))
                    .child(div().text_color(theme.text_muted).child(vm.artist.clone())),
            )
            .child(self.transport_controls(theme, status, cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .gap(theme.gap_small)
                    .child(
                        div()
                            .text_color(theme.text_muted)
                            .child(vm.position_label.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .h(px(4.0))
                            .rounded(theme.radius_small)
                            .bg(theme.border)
                            .child(
                                div()
                                    .h_full()
                                    .rounded(theme.radius_small)
                                    .bg(theme.accent)
                                    .w(relative(vm.progress_fraction.clamp(0.0, 1.0))),
                            ),
                    )
                    .child(
                        div()
                            .text_color(theme.text_muted)
                            .child(vm.duration_label.clone()),
                    ),
            )
            .child(
                div()
                    .px(theme.gap_small)
                    .rounded(theme.radius_small)
                    .bg(theme.surface_active)
                    .text_color(theme.text_muted)
                    .child(vm.quality_label),
            )
            .child(
                div()
                    .w(px(48.0))
                    .text_color(theme.text_muted)
                    .child(format!("{}%", vm.volume_percent)),
            )
    }

    fn transport_controls(
        &mut self,
        theme: &Theme,
        status: PlaybackStatus,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap_small)
            .child(self.transport_button(theme, "prev", "Prev", PlayerBarAction::Previous, cx))
            .child(self.transport_button(
                theme,
                "play-pause",
                if status == PlaybackStatus::Playing {
                    "Pause"
                } else {
                    "Play"
                },
                PlayerBarAction::TogglePlayPause,
                cx,
            ))
            .child(self.transport_button(theme, "next", "Next", PlayerBarAction::Next, cx))
    }

    fn transport_button(
        &mut self,
        theme: &Theme,
        id: &'static str,
        label: &'static str,
        action: PlayerBarAction,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id(SharedString::from(id))
            .px(theme.gap)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .bg(theme.surface_active)
            .text_color(theme.text)
            .hover(|row| row.bg(theme.surface_hover))
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.dispatch_player_action(action, cx);
            }))
            .child(label)
    }
}
