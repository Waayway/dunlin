use app_core::LoginState;
use gpui::component::scroll::ScrollableElement;
use gpui::{
    AnyElement, Context, IntoElement, MouseButton, MouseDownEvent, SharedString, Styled, div,
    prelude::*, px,
};

use crate::app::AppShell;
use crate::components::status::{empty_line, loading_line, retry_block};
use crate::components::tooltip::simple_tooltip;
use crate::loadable::Loadable;
use crate::login_action::LoginAction;
use crate::menu_state::MenuTarget;
use crate::nav::{NavAction, Route};
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

impl AppShell {
    pub(crate) fn render_sidebar(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        if matches!(self.playlists, Loadable::NotRequested) {
            self.playlists = Loadable::Loading;
            let library = self.services.library.clone();
            self.load(
                cx,
                async move { library.playlists().await },
                |shell, loaded| {
                    shell.playlists = loaded;
                },
            );
        }
        let playlists_body: AnyElement = match self.playlists.clone() {
            Loadable::NotRequested | Loadable::Loading => loading_line(theme).into_any_element(),
            Loadable::Failed { message } => retry_block(
                theme,
                &message,
                "retry-playlists",
                cx.listener(|this, _, _, cx| {
                    this.playlists = Loadable::NotRequested;
                    cx.notify();
                }),
            )
            .into_any_element(),
            Loadable::Ready(playlists) if playlists.is_empty() => {
                empty_line(theme, "No playlists yet.").into_any_element()
            }
            Loadable::Ready(playlists) => {
                let mut rows = Vec::new();
                for playlist in playlists {
                    let id = playlist.id.clone();
                    let cover =
                        self.playlist_cover(theme, &playlist, theme.small_cover_size, None, cx);
                    // Right-click opens the shared context menu. No tracks are loaded
                    // for a sidebar row, so the menu shows the rows that do not need
                    // them (favorite, share link, delete).
                    let target = MenuTarget::Playlist {
                        playlist: playlist.clone(),
                        tracks: Vec::new(),
                    };
                    // Truncated to one line with an ellipsis rather than overflowing
                    // into the page next to it; the full name is still a hover tooltip
                    // away. `min_w(0)` is what lets a flex child shrink to the row's
                    // available width at all — without it `truncate()` has nothing to
                    // truncate against, since the box would just grow to fit the text.
                    let name = div()
                        .id(SharedString::from(format!(
                            "sidebar-playlist-name-{}",
                            playlist.id
                        )))
                        .flex_1()
                        .min_w(px(0.0))
                        .truncate()
                        .type_body()
                        .child(playlist.name.clone())
                        .tooltip(simple_tooltip(playlist.name.clone()));
                    rows.push(
                        div()
                            .id(SharedString::from(format!(
                                "sidebar-playlist-{}",
                                playlist.id
                            )))
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                    cx.stop_propagation();
                                    this.open_menu(target.clone(), event.position, window, cx);
                                }),
                            )
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme.gap_small)
                            .px(theme.gap)
                            .py(theme.gap_small)
                            .rounded(theme.radius_small)
                            .cursor_pointer()
                            .text_color(theme.text_muted)
                            .hover(|row| row.bg(theme.surface_hover))
                            .on_click(cx.listener(move |this, _event, _window, cx| {
                                this.navigate(NavAction::OpenPlaylist(id.clone()), cx);
                            }))
                            .child(cover)
                            .child(name),
                    );
                }
                div()
                    .flex()
                    .flex_col()
                    .gap(theme.gap_small)
                    .children(rows)
                    .into_any_element()
            }
        };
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
                    .flex()
                    .flex_col()
                    .gap(theme.gap_small)
                    .child(
                        div()
                            .text_color(theme.text)
                            .type_title3()
                            .mb(theme.gap)
                            .child(crate::brand::APP_NAME),
                    )
                    .child(self.nav_row(
                        theme,
                        "Home",
                        matches!(self.route(), Route::Home),
                        NavAction::GoHome,
                        cx,
                    ))
                    .child(self.nav_row(
                        theme,
                        "Search",
                        matches!(self.route(), Route::Search),
                        NavAction::GoSearch,
                        cx,
                    ))
                    .child(self.nav_row(
                        theme,
                        "My Collection",
                        matches!(self.route(), Route::Collection),
                        NavAction::GoCollection,
                        cx,
                    ))
                    .child(self.nav_row(
                        theme,
                        "History",
                        matches!(self.route(), Route::History),
                        NavAction::GoHistory,
                        cx,
                    ))
                    .child(self.nav_row(
                        theme,
                        "My activity",
                        matches!(self.route(), Route::Activity),
                        NavAction::GoActivity,
                        cx,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .mt(theme.gap)
                            .child(
                                div()
                                    .text_color(theme.text_muted)
                                    .type_label()
                                    .child("Playlists"),
                            )
                            .child(
                                div()
                                    .id("sidebar-new-playlist")
                                    .px(theme.gap_small)
                                    .rounded(theme.radius_small)
                                    .cursor_pointer()
                                    .text_color(theme.text_muted)
                                    .hover(|row| row.text_color(theme.text))
                                    .on_click(cx.listener(|this, _event, window, cx| {
                                        this.open_new_playlist(Vec::new(), window, cx);
                                    }))
                                    .child("+"),
                            ),
                    ),
            )
            // Its own scroll region, independent of the fixed nav links above and the
            // account footer below: `flex_1` + `min_h(0)` is what lets this box shrink
            // below its content's height at all (a flex child's default min-height is
            // its content size, which would just push the footer out of the window
            // instead of scrolling) — the same pattern `app.rs`'s `content_area` uses.
            .child(
                div()
                    .id("sidebar-playlists")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scrollbar()
                    .child(playlists_body),
            )
            .child(self.sidebar_account_footer(theme, cx))
    }

    fn sidebar_account_footer(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let user = match self.services.session.state() {
            LoginState::LoggedIn { user } => user,
            _ => return div(),
        };
        // A column, not a row: the user name plus two actions do not fit across a
        // 220px sidebar, and "Settings" next to "Sign out" under the name still reads as
        // the account block the brief asked for.
        div()
            .flex()
            .flex_col()
            .gap(theme.gap_small)
            .pt(theme.gap)
            .border_t_1()
            .border_color(theme.border)
            .child(
                div()
                    .text_color(theme.text_muted)
                    .type_caption()
                    .child(user),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .id("open-settings")
                            .px(theme.gap_small)
                            .py(theme.gap_small)
                            .rounded(theme.radius_small)
                            .cursor_pointer()
                            .text_color(if matches!(self.route(), Route::Settings) {
                                theme.text
                            } else {
                                theme.text_muted
                            })
                            .when(matches!(self.route(), Route::Settings), |row| {
                                row.bg(theme.surface_active)
                            })
                            .hover(|row| row.bg(theme.surface_hover))
                            .on_click(cx.listener(|this, _event, _window, cx| {
                                this.navigate(NavAction::GoSettings, cx);
                            }))
                            .type_body()
                            .child("Settings"),
                    )
                    .child(
                        div()
                            .id("sign-out")
                            .px(theme.gap_small)
                            .py(theme.gap_small)
                            .rounded(theme.radius_small)
                            .cursor_pointer()
                            .text_color(theme.text_muted)
                            .hover(|row| row.bg(theme.surface_hover))
                            .on_click(cx.listener(|this, _event, _window, cx| {
                                this.dispatch_login_action(LoginAction::SignOut, cx);
                            }))
                            .type_body()
                            .child("Sign out"),
                    ),
            )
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
            .type_body()
            .child(label)
    }
}
