use gpui::assets::IconName;
use gpui::{Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::components::badges::quality_badge;
use crate::components::icon::icon;
use crate::components::tooltip::simple_tooltip;
use crate::nav::{NavAction, Route};
use crate::player_bar_state::PlayerBarViewModel;
use crate::theme::Theme;

/// What the bar's lowest-priority items give up first as the window narrows (see
/// `player_bar/mod.rs`'s width checks) — the brief's "hide the quality pill, then the
/// queue count, then shrink the volume slider", each flag one step further gone.
pub(crate) struct SecondaryWidths {
    pub(crate) show_quality: bool,
    pub(crate) show_queue_count: bool,
    /// Also doubles as D-34's own threshold for the controls row's zone gap (see
    /// `mod.rs`): the same 900px floor where the transport zone's last button and the
    /// secondary zone's first used to end up touching (the repeat button against the
    /// speed tile, the heart against shuffle) with nothing between them.
    pub(crate) narrow_volume: bool,
}

impl AppShell {
    /// The bar's right zone, right-aligned: the quality pill, the playback speed, the
    /// sleep timer, lyrics, queue (with its count) and the volume control.
    pub(crate) fn player_bar_secondary(
        &mut self,
        theme: &Theme,
        vm: &PlayerBarViewModel,
        widths: &SecondaryWidths,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let on_lyrics_page = matches!(self.route(), Route::Lyrics);
        let on_queue_page = matches!(self.route(), Route::Queue);
        let on_now_playing = matches!(self.route(), Route::NowPlaying);

        div()
            .flex_1()
            .flex()
            .flex_row()
            .items_center()
            .justify_end()
            .gap(theme.gap)
            .when(widths.show_quality && vm.has_track, |row| {
                row.child(quality_badge(theme, vm.quality_label.clone()))
            })
            // The speed, in words, only when it is not the normal one — a `1x` badge
            // would be permanent noise, while "1.5x" is worth the width at any tier
            // (it explains why everything sounds wrong).
            .children(self.speed_readout(theme))
            .child(self.speed_button(theme, "player-bar-speed", cx))
            // The countdown in words only at the widest tier (where the quality pill
            // also fits); the moon button itself stays at every width, with the same
            // countdown in its tooltip.
            .when(widths.show_quality, |row| {
                row.children(self.sleep_readout(theme))
            })
            .child(self.sleep_button(theme, "player-bar-sleep", cx))
            .child(self.secondary_icon_button(
                theme,
                "lyrics-page",
                IconName::Mic,
                "Lyrics",
                on_lyrics_page,
                cx.listener(|this, _event, _window, cx| this.toggle_lyrics(cx)),
            ))
            .child(self.player_bar_queue_button(
                theme,
                vm.queue_length,
                widths.show_queue_count,
                on_queue_page,
                cx,
            ))
            .child(self.player_bar_volume(theme, vm, widths.narrow_volume, cx))
            .child(self.secondary_icon_button(
                theme,
                "now-playing-expand",
                IconName::Maximize2,
                "Now playing",
                on_now_playing,
                cx.listener(|this, _event, _window, cx| this.toggle_now_playing(cx)),
            ))
    }

    fn player_bar_queue_button(
        &mut self,
        theme: &Theme,
        queue_length: usize,
        show_count: bool,
        active: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let label = if show_count {
            format!("Queue ({queue_length})")
        } else {
            "Queue".to_string()
        };
        let badge = show_count.then(|| {
            div()
                .text_color(if active {
                    theme.accent_text
                } else {
                    theme.text_muted
                })
                .child(queue_length.to_string())
        });
        div()
            .id("queue-page")
            .px(theme.gap_small)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .flex()
            .items_center()
            .gap(theme.gap_small)
            .cursor_pointer()
            // D-36: bare except while the queue page itself is open — it used to carry
            // a permanent grey tile (`surface_active`) even at rest, the one secondary
            // button besides lyrics/expand that did.
            .when(active, |row| row.bg(theme.accent))
            .text_color(if active {
                theme.accent_text
            } else {
                theme.text
            })
            .when(!active, |row| row.hover(|row| row.bg(theme.surface_hover)))
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.navigate(NavAction::GoQueue, cx);
            }))
            .child(icon(
                IconName::ListMusic,
                theme.icon_size,
                if active {
                    theme.accent_text
                } else {
                    theme.text
                },
            ))
            .children(badge)
            .tooltip(simple_tooltip(label))
    }

    /// Lyrics (and, via `queue_button`, a near-identical shape for the queue): filled
    /// with `theme.accent` while that page is open, bare otherwise (D-36: it used to
    /// carry a permanent grey tile, `surface_active`, even at rest) — distinct from
    /// `transport.rs`'s shuffle/repeat, which only tint the icon, because these two
    /// represent "this page is open", not "this mode is on".
    fn secondary_icon_button(
        &mut self,
        theme: &Theme,
        id: &'static str,
        name: IconName,
        label: &'static str,
        active: bool,
        on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    ) -> impl IntoElement {
        div()
            .id(gpui::SharedString::from(id))
            .w(theme.icon_button_size)
            .h(theme.icon_button_size)
            .rounded(theme.radius_small)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .when(active, |row| row.bg(theme.accent))
            .when(!active, |row| row.hover(|row| row.bg(theme.surface_hover)))
            .on_click(on_click)
            .child(icon(
                name,
                theme.icon_size,
                if active {
                    theme.accent_text
                } else {
                    theme.text
                },
            ))
            .tooltip(simple_tooltip(label))
    }
}
