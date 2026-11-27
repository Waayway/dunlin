use gpui::{Context, IntoElement, SharedString, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::nav::{NavAction, Route};
use crate::theme::Theme;

impl AppShell {
    pub(crate) fn render_sidebar(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let playlists = self.playlists.clone();
        div()
            .w(theme.sidebar_width)
            .h_full()
            .flex()
            .flex_col()
            .bg(theme.surface)
            .border_r_1()
            .border_color(theme.border)
            .p(theme.padding)
            .gap(theme.gap_small)
            .child(
                div()
                    .text_color(theme.text)
                    .mb(theme.gap)
                    .child("tidal-app"),
            )
            .child(self.nav_row(
                theme,
                "Home",
                matches!(self.route, Route::Home),
                NavAction::GoHome,
                cx,
            ))
            .child(self.nav_row(
                theme,
                "Search",
                matches!(self.route, Route::Search),
                NavAction::GoSearch,
                cx,
            ))
            .child(self.nav_row(
                theme,
                "My Collection",
                matches!(self.route, Route::Collection),
                NavAction::GoCollection,
                cx,
            ))
            .child(
                div()
                    .text_color(theme.text_muted)
                    .mt(theme.gap)
                    .child("Playlists"),
            )
            .children(playlists.into_iter().map(|playlist| {
                div()
                    .px(theme.gap)
                    .py(theme.gap_small)
                    .rounded(theme.radius_small)
                    .text_color(theme.text_muted)
                    .child(playlist.name)
            }))
    }

    pub(crate) fn nav_row(
        &mut self,
        theme: &Theme,
        label: &'static str,
        active: bool,
        action: NavAction,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id(SharedString::from(label))
            .px(theme.gap)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .text_color(if active { theme.text } else { theme.text_muted })
            .when(active, |row| row.bg(theme.surface_active))
            .hover(|row| row.bg(theme.surface_hover))
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.navigate(action.clone(), cx);
            }))
            .child(label)
    }
}
