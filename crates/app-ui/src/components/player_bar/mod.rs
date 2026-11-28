//! The two-row player bar: a full-width seek row on top, a three-zone controls row
//! below (now-playing / transport / secondary), split one concern per file so no
//! module here comes close to the ~300-line guideline — the single-file version this
//! replaced was 440 lines.

mod now_playing;
mod secondary;
mod seek_row;
mod transport;
mod volume;

use gpui::{Context, IntoElement, Styled, Window, div, prelude::*};

use crate::app::AppShell;
use crate::player_bar_state;
use crate::theme::Theme;

use secondary::SecondaryWidths;

impl AppShell {
    pub(crate) fn render_player_bar(
        &mut self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let state = self.services.player.state();
        let status = state.status;
        let vm = player_bar_state::view_model(&state);
        let visible_error = vm
            .error
            .as_ref()
            .filter(|message| Some(*message) != self.player_error_dismissed.as_ref())
            .cloned();
        let widths = responsive_widths(theme, window);

        let seek_row = self.player_bar_seek_row(theme, &vm, cx);
        let now_playing = self.player_bar_now_playing(theme, &vm, cx);
        let transport =
            self.player_bar_transport(theme, status, vm.shuffle, vm.repeat, vm.repeat_icon(), cx);
        let secondary = self.player_bar_secondary(theme, &vm, &widths, cx);

        div()
            .flex()
            .flex_col()
            .w_full()
            .bg(theme.surface)
            .border_t_1()
            .border_color(theme.border)
            .when_some(visible_error, |column, message| {
                column.child(self.player_error_line(theme, message, cx))
            })
            .child(seek_row)
            .child(
                div()
                    .h(theme.player_bar_controls_row_height)
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .px(theme.padding)
                    .child(now_playing)
                    .child(transport)
                    .child(secondary),
            )
    }

    fn player_error_line(
        &mut self,
        theme: &Theme,
        message: String,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(theme.gap)
            .px(theme.padding)
            .py(theme.gap_small)
            .bg(theme.surface_active)
            .text_color(theme.danger)
            .child(format!("Error: {message}"))
            .child(
                div()
                    .id("player-error-dismiss")
                    .cursor_pointer()
                    .text_color(theme.text_muted)
                    .hover(|row| row.text_color(theme.text))
                    .on_click(cx.listener(|this, _event, _window, cx| {
                        this.dismiss_player_error(cx);
                    }))
                    .child("Dismiss"),
            )
    }
}

/// The bar's three responsive tiers, applied in the order the brief gives things up as
/// the window narrows: the quality pill first, then the queue count, then the volume
/// slider shrinks. All three are gone by `player_bar_breakpoint_narrow` (900px, the
/// floor the brief tests at), so the bar never needs to wrap or overflow below it.
fn responsive_widths(theme: &Theme, window: &Window) -> SecondaryWidths {
    let width = window.viewport_size().width;
    SecondaryWidths {
        show_quality: width >= theme.player_bar_breakpoint_wide,
        show_queue_count: width >= theme.player_bar_breakpoint_medium,
        narrow_volume: width <= theme.player_bar_breakpoint_narrow,
    }
}
