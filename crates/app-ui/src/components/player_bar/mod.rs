//! The two-row player bar: a full-width seek row on top, a three-zone controls row
//! below (now-playing / transport / secondary), split one concern per file so no
//! module here comes close to the ~300-line guideline — the single-file version this
//! replaced was 440 lines.

mod now_playing;
mod secondary;
mod seek_row;
mod transport;
mod volume;

use gpui::{Context, IntoElement, SharedString, Styled, Window, div, prelude::*};

use crate::app::AppShell;
use crate::player_bar_state::{self, PlayerBarAction};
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
        let vm = player_bar_state::view_model(&state);
        let visible_error = vm
            .error
            .as_ref()
            .filter(|message| Some(*message) != self.player_error_dismissed.as_ref())
            .cloned();
        let widths = responsive_widths(theme, window);

        let seek_row = self.player_bar_seek_row(theme, &vm, cx);
        let now_playing = self.player_bar_now_playing(theme, &vm, cx);
        let transport = self.player_bar_transport(theme, &vm, cx);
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
                    // D-34: without a gap here, the two `flex_1` zones either side of
                    // the centred transport group can shrink until they touch it
                    // directly; doubled at the narrow tier, where both zones are
                    // already down to their smallest content and need the most room.
                    .gap(if widths.narrow_volume {
                        theme.gap + theme.gap
                    } else {
                        theme.gap
                    })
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
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme.gap)
                    .child(player_error_action(
                        theme,
                        "player-error-retry",
                        "Try again",
                        cx.listener(|this, _event, _window, cx| {
                            this.dispatch_player_action(PlayerBarAction::TogglePlayPause, cx);
                        }),
                    ))
                    .child(player_error_action(
                        theme,
                        "player-error-skip",
                        "Skip",
                        cx.listener(|this, _event, _window, cx| {
                            this.dispatch_player_action(PlayerBarAction::Next, cx);
                        }),
                    ))
                    .child(player_error_action(
                        theme,
                        "player-error-dismiss",
                        "Dismiss",
                        cx.listener(|this, _event, _window, cx| {
                            this.dismiss_player_error(cx);
                        }),
                    )),
            )
    }
}

/// One of the player error line's text actions ("Try again", "Skip", "Dismiss" — D20):
/// muted, brightening on hover, same look the status line's own links use.
fn player_error_action<F>(
    theme: &Theme,
    id: &'static str,
    label: &'static str,
    on_click: F,
) -> impl IntoElement + use<F>
where
    F: Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
{
    div()
        .id(SharedString::from(id))
        .cursor_pointer()
        .text_color(theme.text_muted)
        .hover(|row| row.text_color(theme.text))
        .on_click(on_click)
        .child(label)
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
