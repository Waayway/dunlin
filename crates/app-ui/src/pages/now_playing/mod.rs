//! The fullscreen Now Playing view: the big cover and track info on the left, a
//! switchable Lyrics/Queue panel on the right, reached as `Route::NowPlaying`. Split
//! one concern per file, same shape as `components/player_bar/`.

mod color;
mod layout;
mod left;
mod right;

use gpui::assets::IconName;
use gpui::{Context, IntoElement, Styled, Window, div, prelude::*, px};

use crate::app::AppShell;
use crate::components::icon::icon;
use crate::components::tooltip::simple_tooltip;
use crate::loadable::{Loadable, run_through_background};
use crate::nav::{NavAction, Route};
use crate::player_bar_state;
use crate::theme::Theme;

pub(crate) use layout::PanelLayout;

impl AppShell {
    /// The whole view: a header (hide-panel / OS-fullscreen / collapse), then the left
    /// column and the right panel side by side (or stacked, below
    /// `theme.player_bar_breakpoint_medium`).
    pub(crate) fn render_now_playing(
        &mut self,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let state = self.services.player.state();
        let vm = player_bar_state::view_model(&state);
        let viewport = window.viewport_size();
        let panel_layout = layout::panel_layout(viewport.width, theme);
        let cover_size = layout::cover_size_for(viewport.height, theme);
        let show_panel = !self.now_playing_panel_hidden;

        // The same `cover_size` the left column actually renders at (not a fixed
        // `theme.now_playing_cover_max`): a different size would ask `services.images`
        // for a different TIDAL size tier/URL than the one already cached for the
        // visible cover, so the background colour would key off a URL nothing else
        // ever fetches and never resolve.
        let cover_path = self.cover_local_path(vm.cover.as_ref(), cover_size, cx);
        let background_color = self.now_playing_background_color(cover_path, cx);
        let background = color::background_gradient(theme, background_color);

        let left = self.now_playing_left(theme, &vm, cover_size, cx);
        let right = show_panel.then(|| self.now_playing_right(theme, window, cx));

        let body = match panel_layout {
            // No `.items_center()` here: the row's cross axis is vertical, and
            // centering it would size the right panel to its own intrinsic height
            // instead of stretching it to the row's full height — which is what the
            // tab strip and the lyrics/queue content inside it need to lay out in at
            // all (found by screenshot: both rendered with zero height and vanished).
            // `now_playing_left` centers its own content vertically instead, now that
            // it is the one being stretched.
            PanelLayout::SideBySide => div()
                .id("now-playing-body")
                .flex_1()
                .min_h(px(0.0))
                .flex()
                .flex_row()
                .justify_center()
                .gap(theme.padding)
                .p(theme.padding)
                .child(left)
                .children(right),
            PanelLayout::Stacked => div()
                .id("now-playing-body")
                .flex_1()
                .min_h(px(0.0))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .items_center()
                .gap(theme.padding)
                .p(theme.padding)
                .child(left)
                .children(right),
        };

        div()
            .id("now-playing")
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .bg(background)
            .text_color(theme.text)
            .child(self.now_playing_header(theme, window, show_panel, cx))
            .child(body)
    }

    fn now_playing_header(
        &mut self,
        theme: &Theme,
        window: &Window,
        show_panel: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let fullscreen = window.is_fullscreen();
        div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_end()
            .gap(theme.gap_small)
            .p(theme.gap)
            // The playback speed and the sleep timer, ahead of the view's own three
            // buttons: the same two controls the player bar carries, with their readouts
            // spelled out beside them (there is room here, and this is the view a
            // listener who has changed either of them is looking at).
            .children(self.speed_readout(theme))
            .child(self.speed_button(theme, "now-playing-speed", false, cx))
            .children(self.sleep_readout(theme))
            .child(self.sleep_button(theme, "now-playing-sleep", false, cx))
            .child(self.now_playing_header_button(
                theme,
                "now-playing-toggle-panel",
                if show_panel {
                    IconName::PanelRightClose
                } else {
                    IconName::PanelRightOpen
                },
                if show_panel {
                    "Hide panel"
                } else {
                    "Show panel"
                },
                cx.listener(|this, _event, _window, cx| {
                    this.now_playing_panel_hidden = !this.now_playing_panel_hidden;
                    cx.notify();
                }),
            ))
            .child(self.now_playing_header_button(
                theme,
                "now-playing-fullscreen",
                if fullscreen {
                    IconName::Minimize
                } else {
                    IconName::Maximize
                },
                if fullscreen {
                    "Exit fullscreen"
                } else {
                    "Fullscreen"
                },
                cx.listener(|_this, _event, window, _cx| {
                    window.toggle_fullscreen();
                }),
            ))
            .child(self.now_playing_header_button(
                theme,
                "now-playing-collapse",
                IconName::Minimize2,
                "Close",
                cx.listener(|this, _event, _window, cx| this.toggle_now_playing(cx)),
            ))
    }

    fn now_playing_header_button(
        &mut self,
        theme: &Theme,
        id: &'static str,
        name: IconName,
        label: &'static str,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> impl IntoElement {
        div()
            .id(id)
            .w(theme.icon_button_size)
            .h(theme.icon_button_size)
            .rounded(theme.radius_small)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|row| row.bg(theme.surface_hover))
            .on_click(on_click)
            .child(icon(name, theme.icon_size, theme.text))
            .tooltip(simple_tooltip(label))
    }

    /// The cover's cached dominant colour, computed at most once per local file path
    /// and never on this (the UI) thread — `color::dominant_color_from_path` decodes
    /// and downscales the image, which runs through `services.background` exactly like
    /// `AppShell::cover_path`'s own fetch does. `None` while there is no cover, or while
    /// the colour is still being computed; the caller falls back to a plain surface
    /// wash either way (see `color::background_gradient`).
    fn now_playing_background_color(
        &mut self,
        path: Option<std::path::PathBuf>,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Rgba> {
        let path = path?;
        match self.now_playing_color_cache.get(&path) {
            Some(Loadable::Ready(color)) => return Some(*color),
            Some(_) => return None,
            None => {}
        }

        self.now_playing_color_cache
            .insert(path.clone(), Loadable::Loading);
        let runtime = self.services.background.clone();
        let path_for_task = path.clone();
        cx.spawn(async move |this, cx| {
            let result = run_through_background(runtime, async move {
                color::dominant_color_from_path(&path_for_task)
            })
            .await;
            let _ = this.update(cx, |shell, cx| {
                shell
                    .now_playing_color_cache
                    .insert(path, Loadable::from_result(result));
                cx.notify();
            });
        })
        .detach();
        None
    }

    /// The player bar's expand button (and the cover click it replaces) and the `F`
    /// shortcut: open the view, or leave it again if it is already open (`Back`, so it
    /// does not pile up history entries) — same shape as `toggle_lyrics`.
    pub(crate) fn toggle_now_playing(&mut self, cx: &mut Context<Self>) {
        if matches!(self.route(), Route::NowPlaying) {
            self.navigate(NavAction::Back, cx);
        } else {
            self.navigate(NavAction::GoNowPlaying, cx);
        }
    }
}

/// Whether the plain `F` key should toggle the Now Playing view: not while a text box
/// has the focus (typing an "f" must stay an "f"), and not with a modifier held (that is
/// some other shortcut, e.g. a future Cmd+F / Ctrl+F — the search box already claims
/// Ctrl+F, checked by its own, separate match arm before this one is reached).
pub(crate) fn now_playing_shortcut_should_fire(key: &str, modified: bool, typing: bool) -> bool {
    key == "f" && !modified && !typing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fires_on_a_plain_f_with_nothing_focused() {
        assert!(now_playing_shortcut_should_fire("f", false, false));
    }

    #[test]
    fn does_not_fire_while_a_text_box_is_focused() {
        assert!(!now_playing_shortcut_should_fire("f", false, true));
    }

    #[test]
    fn does_not_fire_with_a_modifier_held() {
        assert!(!now_playing_shortcut_should_fire("f", true, false));
        assert!(!now_playing_shortcut_should_fire("f", true, true));
    }

    #[test]
    fn does_not_fire_for_another_key() {
        assert!(!now_playing_shortcut_should_fire("g", false, false));
        assert!(!now_playing_shortcut_should_fire("escape", false, false));
    }
}
