use app_core::{AlbumDetail, BoxFuture, LoginState, Playlist, SearchResults, Services, Track};
use gpui::{
    AnyElement, App, Context, FocusHandle, Focusable, IntoElement, KeyDownEvent, Render, Styled,
    Window, div, prelude::*,
};

use crate::login_action::LoginAction;
use crate::nav::{NavAction, Route, reduce as reduce_route};
use crate::player_bar_state::{self, PlayerBarAction, PlayerIntent};
use crate::theme::Theme;

/// The whole shell: one entity owns navigation, the services facade and UI-local state,
/// and farms out rendering to per-concern methods defined in sibling files (components/,
/// pages/). Depends only on `app_core::Services` (trait objects), never on a concrete
/// implementation, so it works the same whether the services are fakes or the real thing.
pub struct AppShell {
    pub(crate) root_focus: FocusHandle,
    pub(crate) route: Route,
    pub(crate) services: Services,
    pub(crate) playlists: Vec<Playlist>,
    pub(crate) search_query: String,
    pub(crate) search_focus: FocusHandle,
    pub(crate) search_results: SearchResults,
    pub(crate) current_album: Option<AlbumDetail>,
    pub(crate) login_redirect_input: String,
    pub(crate) login_redirect_focus: FocusHandle,
    pub(crate) catalog_available: bool,
}

impl AppShell {
    /// `catalog_available` is `false` in real mode until phase 1b wires up real catalog
    /// data: catalog pages then show "Not available yet" instead of calling into
    /// `services` (which would just be a stand-in that always errors).
    pub fn new(services: Services, catalog_available: bool, cx: &mut Context<Self>) -> Self {
        let playlists = pollster::block_on(services.library.playlists()).unwrap_or_default();
        Self {
            root_focus: cx.focus_handle(),
            route: Route::default(),
            services,
            playlists,
            search_query: String::new(),
            search_focus: cx.focus_handle(),
            search_results: SearchResults::default(),
            current_album: None,
            login_redirect_input: String::new(),
            login_redirect_focus: cx.focus_handle(),
            catalog_available,
        }
    }

    pub(crate) fn navigate(&mut self, action: NavAction, cx: &mut Context<Self>) {
        if let NavAction::OpenAlbum(id) = &action {
            self.current_album = pollster::block_on(self.services.catalog.album(id.clone())).ok();
        }
        self.route = reduce_route(&self.route, action);
        cx.notify();
    }

    pub(crate) fn dispatch_player_action(
        &mut self,
        action: PlayerBarAction,
        cx: &mut Context<Self>,
    ) {
        let intent = player_bar_state::reduce(self.services.player.state().status, action);
        let _ = match intent {
            PlayerIntent::Play => pollster::block_on(self.services.player.play()),
            PlayerIntent::Pause => pollster::block_on(self.services.player.pause()),
            PlayerIntent::Next => pollster::block_on(self.services.player.next()),
            PlayerIntent::Previous => pollster::block_on(self.services.player.previous()),
            PlayerIntent::SetVolume(volume) => {
                pollster::block_on(self.services.player.set_volume(volume))
            }
        };
        cx.notify();
    }

    pub(crate) fn play_track_now(
        &mut self,
        tracks: Vec<Track>,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        let _ = pollster::block_on(self.services.player.load_queue(tracks, index));
        let _ = pollster::block_on(self.services.player.play());
        cx.notify();
    }

    pub(crate) fn handle_search_key(&mut self, event: &KeyDownEvent, clipboard: Option<String>) {
        let modifiers = event.keystroke.modifiers;
        match event.keystroke.key.as_str() {
            _ if crate::paste::is_paste(&event.keystroke) => {
                if let Some(text) = clipboard {
                    self.search_query
                        .push_str(&crate::paste::single_line(&text));
                }
            }
            "backspace" => {
                self.search_query.pop();
            }
            "escape" => {
                self.search_query.clear();
            }
            _ if modifiers.control || modifiers.alt || modifiers.platform || modifiers.function => {
            }
            _ => {
                if let Some(chars) = &event.keystroke.key_char {
                    self.search_query.push_str(chars);
                }
            }
        }
        self.search_results =
            pollster::block_on(self.services.catalog.search(self.search_query.clone()))
                .unwrap_or_default();
    }

    pub(crate) fn handle_redirect_url_key(
        &mut self,
        event: &KeyDownEvent,
        clipboard: Option<String>,
    ) {
        let modifiers = event.keystroke.modifiers;
        match event.keystroke.key.as_str() {
            _ if crate::paste::is_paste(&event.keystroke) => {
                if let Some(text) = clipboard {
                    self.login_redirect_input
                        .push_str(&crate::paste::single_line(&text));
                }
            }
            "backspace" => {
                self.login_redirect_input.pop();
            }
            "escape" => {
                self.login_redirect_input.clear();
            }
            _ if modifiers.control || modifiers.alt || modifiers.platform || modifiers.function => {
            }
            _ => {
                if let Some(chars) = &event.keystroke.key_char {
                    self.login_redirect_input.push_str(chars);
                }
            }
        }
    }

    /// Dispatches a login intent as a sequence of `Session` steps, run on
    /// `services.background` (a real async runtime in real mode, immediate in `--fake`
    /// mode) and notifying after each step so the screen updates as soon as it can — e.g.
    /// the device code appears before the (potentially long) wait for approval finishes.
    pub(crate) fn dispatch_login_action(&mut self, action: LoginAction, cx: &mut Context<Self>) {
        let session = self.services.session.clone();
        let steps: Vec<BoxFuture<'static, ()>> = match action {
            LoginAction::SignInBrowser => vec![{
                let session = session.clone();
                Box::pin(async move {
                    let _ = session.start_login().await;
                })
            }],
            LoginAction::SignInDevice => vec![
                {
                    let session = session.clone();
                    Box::pin(async move {
                        let _ = session.start_device_login().await;
                    })
                },
                {
                    let session = session.clone();
                    Box::pin(async move {
                        let _ = session.poll_device_login().await;
                    })
                },
            ],
            LoginAction::SubmitRedirectUrl => {
                let url = self.login_redirect_input.clone();
                self.login_redirect_input.clear();
                vec![Box::pin(async move {
                    let _ = session.finish_login(url).await;
                })]
            }
            LoginAction::RetryLogin | LoginAction::CancelLogin | LoginAction::SignOut => {
                vec![Box::pin(async move {
                    let _ = session.logout().await;
                })]
            }
        };
        self.run_background_steps(steps, cx);
    }

    fn run_background_steps(&mut self, steps: Vec<BoxFuture<'static, ()>>, cx: &mut Context<Self>) {
        let runtime = self.services.background.clone();
        cx.spawn(async move |this, cx| {
            for step in steps {
                runtime.run(step).await;
                if this.update(cx, |_this, cx| cx.notify()).is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    fn handle_global_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let modifiers = event.keystroke.modifiers;
        match event.keystroke.key.as_str() {
            "f" if modifiers.control => {
                self.navigate(NavAction::GoSearch, cx);
                self.search_focus.focus(window, cx);
            }
            "space" if !modifiers.modified() => {
                self.dispatch_player_action(PlayerBarAction::TogglePlayPause, cx);
            }
            _ => {}
        }
    }

    fn render_content(
        &mut self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !self.catalog_available {
            return div()
                .p(theme.padding)
                .text_color(theme.text_muted)
                .child("Not available yet")
                .into_any_element();
        }
        match self.route.clone() {
            Route::Home => self.render_home(theme, cx).into_any_element(),
            Route::Search => self.render_search(theme, window, cx).into_any_element(),
            Route::Collection => self.render_collection(theme, cx).into_any_element(),
            Route::Album(_) => self.render_album(theme, cx).into_any_element(),
        }
    }
}

impl Focusable for AppShell {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.root_focus.clone()
    }
}

impl Render for AppShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        if !matches!(self.services.session.state(), LoginState::LoggedIn { .. }) {
            return self.render_login(&theme, window, cx).into_any_element();
        }
        div()
            .id("app-shell")
            .track_focus(&self.root_focus)
            .key_context("AppShell")
            .on_key_down(cx.listener(|this, event, window, cx| {
                this.handle_global_key(event, window, cx);
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background)
            .text_color(theme.text)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h(gpui::px(0.0))
                    .child(self.render_sidebar(&theme, cx))
                    .child(
                        div()
                            .id("content-area")
                            .flex_1()
                            .overflow_y_scroll()
                            .child(self.render_content(&theme, window, cx)),
                    ),
            )
            .child(self.render_player_bar(&theme, cx))
            .into_any_element()
    }
}
