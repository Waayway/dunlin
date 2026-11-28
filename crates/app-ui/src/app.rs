use std::future::Future;
use std::time::Duration;

use app_core::{
    AlbumDetail, BoxFuture, CoreError, HomeSection, LoginState, PlayContext, Playlist,
    SearchResults, Services, Track, TrackDuration,
};
use gpui::{
    AnyElement, App, Context, FocusHandle, Focusable, IntoElement, KeyDownEvent, Render, Styled,
    Window, div, prelude::*,
};

use crate::loadable::{Loadable, run_through_background};
use crate::login_action::LoginAction;
use crate::nav::{NavAction, Route, reduce as reduce_route};
use crate::pages::collection::CollectionData;
use crate::player_bar_state::{self, PlayerBarAction, PlayerIntent};
use crate::player_watch;
use crate::theme::Theme;

/// The whole shell: one entity owns navigation, the services facade and UI-local state,
/// and farms out rendering to per-concern methods defined in sibling files (components/,
/// pages/). Depends only on `app_core::Services` (trait objects), never on a concrete
/// implementation, so it works the same whether the services are fakes or the real thing.
pub struct AppShell {
    pub(crate) root_focus: FocusHandle,
    pub(crate) route: Route,
    pub(crate) services: Services,
    pub(crate) home: Loadable<Vec<HomeSection>>,
    pub(crate) playlists: Loadable<Vec<Playlist>>,
    pub(crate) search_query: String,
    pub(crate) search_focus: FocusHandle,
    pub(crate) search_results: Loadable<SearchResults>,
    pub(crate) search_generation: u64,
    pub(crate) current_album: Loadable<AlbumDetail>,
    pub(crate) collection: Loadable<CollectionData>,
    pub(crate) login_redirect_input: String,
    pub(crate) login_redirect_focus: FocusHandle,
    /// The last player error the user dismissed, so it stays hidden until a *different*
    /// error (or none) replaces it — `Player` itself has no "clear the error" method, and
    /// dismissing is a UI-local concern, not a transport action.
    pub(crate) player_error_dismissed: Option<String>,
}

impl AppShell {
    pub fn new(services: Services, cx: &mut Context<Self>) -> Self {
        player_watch::spawn(&services, cx);
        Self {
            root_focus: cx.focus_handle(),
            route: Route::default(),
            services,
            home: Loadable::NotRequested,
            playlists: Loadable::NotRequested,
            search_query: String::new(),
            search_focus: cx.focus_handle(),
            search_results: Loadable::NotRequested,
            search_generation: 0,
            current_album: Loadable::NotRequested,
            collection: Loadable::NotRequested,
            login_redirect_input: String::new(),
            login_redirect_focus: cx.focus_handle(),
            player_error_dismissed: None,
        }
    }

    /// Runs `future` on `services.background` (never on gpui's own executor — see
    /// `loadable::run_through_background`) and stores its outcome through `apply`
    /// once it completes, notifying so the UI re-renders. The same `cx.spawn` +
    /// `services.background` pair `dispatch_login_action` uses, just generalized to
    /// carry a typed result back into a `Loadable` field instead of firing a
    /// sequence of side-effecting steps.
    pub(crate) fn load<T, Fut>(
        &mut self,
        cx: &mut Context<Self>,
        future: Fut,
        apply: impl FnOnce(&mut Self, Loadable<T>) + 'static,
    ) where
        T: Send + 'static,
        Fut: Future<Output = Result<T, CoreError>> + Send + 'static,
    {
        let runtime = self.services.background.clone();
        cx.spawn(async move |this, cx| {
            let result = run_through_background(runtime, future).await;
            let _ = this.update(cx, |shell, cx| {
                apply(shell, Loadable::from_result(result));
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn navigate(&mut self, action: NavAction, cx: &mut Context<Self>) {
        if let NavAction::OpenAlbum(id) = &action {
            self.load_album(id.clone(), cx);
        }
        self.route = reduce_route(&self.route, action);
        cx.notify();
    }

    pub(crate) fn load_album(&mut self, id: app_core::AlbumId, cx: &mut Context<Self>) {
        self.current_album = Loadable::Loading;
        let catalog = self.services.catalog.clone();
        self.load(
            cx,
            async move { catalog.album(id).await },
            |shell, loaded| {
                shell.current_album = loaded;
            },
        );
    }

    /// Dispatches a player bar intent through `services.background`, the same mechanism
    /// `load`/`dispatch_login_action` use — never `pollster::block_on` on the UI thread.
    /// The outer `async move` block owns `player` (an `Arc<dyn Player>`), which is what
    /// lets the inner `player.play()`-style calls (each a `BoxFuture<'_, _>` borrowing
    /// `&player`) still produce a `'static` step: the borrow never escapes this block.
    pub(crate) fn dispatch_player_action(
        &mut self,
        action: PlayerBarAction,
        cx: &mut Context<Self>,
    ) {
        let intent = player_bar_state::reduce(self.services.player.state().status, action);
        let player = self.services.player.clone();
        let step: BoxFuture<'static, ()> = Box::pin(async move {
            let _ = match intent {
                PlayerIntent::Play => player.play().await,
                PlayerIntent::Pause => player.pause().await,
                PlayerIntent::Next => player.next().await,
                PlayerIntent::Previous => player.previous().await,
                PlayerIntent::SetVolume(volume) => player.set_volume(volume).await,
            };
        });
        self.run_background_steps(vec![step], cx);
    }

    /// The seek bar's click/drag handler: `fraction` (0.0 to 1.0) is converted to a
    /// position against the *current* track's duration here (the pure
    /// `player_bar_state::reduce` has no notion of a track to seek within).
    pub(crate) fn dispatch_seek(&mut self, fraction: f32, cx: &mut Context<Self>) {
        let state = self.services.player.state();
        let Some(track) = state.current_track() else {
            return;
        };
        let position = TrackDuration::from_secs(
            (track.duration.as_secs() as f64 * fraction.clamp(0.0, 1.0) as f64) as u64,
        );
        let player = self.services.player.clone();
        let step: BoxFuture<'static, ()> = Box::pin(async move {
            let _ = player.seek(position).await;
        });
        self.run_background_steps(vec![step], cx);
    }

    /// Hides the player bar's current error line until a different error (or none)
    /// replaces it.
    pub(crate) fn dismiss_player_error(&mut self, cx: &mut Context<Self>) {
        self.player_error_dismissed = self.services.player.state().error;
        cx.notify();
    }

    pub(crate) fn play_track_now(
        &mut self,
        tracks: Vec<Track>,
        index: usize,
        context: PlayContext,
        cx: &mut Context<Self>,
    ) {
        self.player_error_dismissed = None;
        let player = self.services.player.clone();
        let step: BoxFuture<'static, ()> = Box::pin(async move {
            let _ = player.load_queue(tracks, index, context).await;
            let _ = player.play().await;
        });
        self.run_background_steps(vec![step], cx);
    }

    pub(crate) fn handle_search_key(
        &mut self,
        event: &KeyDownEvent,
        clipboard: Option<String>,
        cx: &mut Context<Self>,
    ) {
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
        self.trigger_search(cx);
    }

    /// Debounces ~250ms after the last keystroke before calling `Catalog::search`,
    /// and ignores the response if a newer search started in the meantime (a
    /// `search_generation` counter bumped on every keystroke, captured here and
    /// checked both before firing the request and before applying its result).
    pub(crate) fn trigger_search(&mut self, cx: &mut Context<Self>) {
        self.search_generation += 1;
        let generation = self.search_generation;
        let query = self.search_query.trim().to_string();
        if query.is_empty() {
            self.search_results = Loadable::NotRequested;
            return;
        }

        let runtime = self.services.background.clone();
        let catalog = self.services.catalog.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;
            let still_current = this
                .update(cx, |shell, _| shell.search_generation == generation)
                .unwrap_or(false);
            if !still_current {
                return;
            }
            if this
                .update(cx, |shell, cx| {
                    shell.search_results = Loadable::Loading;
                    cx.notify();
                })
                .is_err()
            {
                return;
            }

            let result =
                run_through_background(runtime, async move { catalog.search(query).await }).await;
            let _ = this.update(cx, |shell, cx| {
                if shell.search_generation == generation {
                    shell.search_results = Loadable::from_result(result);
                    cx.notify();
                }
            });
        })
        .detach();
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
