use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::time::Duration;

use app_core::{
    AlbumDetail, ArtistDetail, BoxFuture, CoreError, HomeSection, LoginState, PlayContext,
    Playlist, PlaylistDetail, SearchResults, Services, Track, TrackDuration,
};
use gpui::{
    AnyElement, App, Context, FocusHandle, Focusable, IntoElement, KeyDownEvent, MouseButton,
    NavigationDirection, Render, Styled, Window, div, prelude::*,
};

use crate::components::context_menu::OpenMenu;
use crate::components::favorites::FavoriteIds;
use crate::loadable::{Loadable, run_through_background};
use crate::login_action::LoginAction;
use crate::nav::{NavAction, NavHistory, Route, reduce as reduce_nav};
use crate::pages::collection::{CollectionData, CollectionTab};
use crate::paste;
use crate::player_bar_state::{self, PlayerBarAction, PlayerIntent};
use crate::player_watch;
use crate::playlist_edit::NewPlaylistDraft;
use crate::queue_action::{self, QueueAction, QueueIntent};
use crate::theme::Theme;

/// How far the Left/Right arrow shortcuts seek.
const SEEK_STEP_SECS: i64 = 5;

/// The whole shell: one entity owns navigation, the services facade and UI-local state,
/// and farms out rendering to per-concern methods defined in sibling files (components/,
/// pages/). Depends only on `app_core::Services` (trait objects), never on a concrete
/// implementation, so it works the same whether the services are fakes or the real thing.
pub struct AppShell {
    pub(crate) root_focus: FocusHandle,
    pub(crate) nav: NavHistory,
    pub(crate) services: Services,
    pub(crate) home: Loadable<Vec<HomeSection>>,
    pub(crate) playlists: Loadable<Vec<Playlist>>,
    pub(crate) search_query: String,
    pub(crate) search_focus: FocusHandle,
    pub(crate) search_results: Loadable<SearchResults>,
    pub(crate) search_generation: u64,
    pub(crate) current_album: Loadable<AlbumDetail>,
    pub(crate) current_artist: Loadable<ArtistDetail>,
    pub(crate) current_playlist: Loadable<PlaylistDetail>,
    pub(crate) collection: Loadable<CollectionData>,
    pub(crate) collection_tab: CollectionTab,
    pub(crate) login_redirect_input: String,
    pub(crate) login_redirect_focus: FocusHandle,
    /// The last player error the user dismissed, so it stays hidden until a *different*
    /// error (or none) replaces it — `Player` itself has no "clear the error" method, and
    /// dismissing is a UI-local concern, not a transport action.
    pub(crate) player_error_dismissed: Option<String>,
    pub(crate) cover_cache: HashMap<String, Loadable<PathBuf>>,
    pub(crate) favorite_ids: Loadable<FavoriteIds>,
    pub(crate) favorite_error: Option<String>,
    /// The open context menu, if any (`components/context_menu.rs`).
    pub(crate) menu: Option<OpenMenu>,
    pub(crate) new_playlist: Option<NewPlaylistDraft>,
    pub(crate) new_playlist_focus: FocusHandle,
    /// The playlist a delete has been asked for but not yet confirmed.
    pub(crate) pending_delete: Option<app_core::PlaylistId>,
    pub(crate) playlist_error: Option<String>,
}

impl AppShell {
    pub fn new(services: Services, cx: &mut Context<Self>) -> Self {
        player_watch::spawn(&services, cx);
        Self {
            root_focus: cx.focus_handle(),
            nav: NavHistory::default(),
            services,
            home: Loadable::NotRequested,
            playlists: Loadable::NotRequested,
            search_query: String::new(),
            search_focus: cx.focus_handle(),
            search_results: Loadable::NotRequested,
            search_generation: 0,
            current_album: Loadable::NotRequested,
            current_artist: Loadable::NotRequested,
            current_playlist: Loadable::NotRequested,
            collection: Loadable::NotRequested,
            collection_tab: CollectionTab::default(),
            login_redirect_input: String::new(),
            login_redirect_focus: cx.focus_handle(),
            player_error_dismissed: None,
            cover_cache: HashMap::new(),
            favorite_ids: Loadable::NotRequested,
            favorite_error: None,
            menu: None,
            new_playlist: None,
            new_playlist_focus: cx.focus_handle(),
            pending_delete: None,
            playlist_error: None,
        }
    }

    pub(crate) fn route(&self) -> &Route {
        self.nav.current()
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

    /// Applies `action` to the navigation history, then — if that actually landed on a
    /// new route (a fresh `Back`/`Forward` that hit the end of history is a no-op) —
    /// kicks off that route's load. Detail pages reload every time their route is
    /// entered, whether by a fresh click or by `Back`/`Forward`, the same as clicking
    /// the same album twice already did before history existed.
    pub(crate) fn navigate(&mut self, action: NavAction, cx: &mut Context<Self>) {
        let previous = self.route().clone();
        self.nav = reduce_nav(&self.nav, action);
        let current = self.route().clone();
        if current != previous {
            match &current {
                Route::Album(id) => self.load_album(id.clone(), cx),
                Route::Artist(id) => self.load_artist(id.clone(), cx),
                Route::Playlist(id) => self.load_playlist(id.clone(), cx),
                Route::Home | Route::Search | Route::Collection | Route::Queue => {}
            }
        }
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

    pub(crate) fn load_artist(&mut self, id: app_core::ArtistId, cx: &mut Context<Self>) {
        self.current_artist = Loadable::Loading;
        let catalog = self.services.catalog.clone();
        self.load(
            cx,
            async move { catalog.artist(id).await },
            |shell, loaded| {
                shell.current_artist = loaded;
            },
        );
    }

    pub(crate) fn load_playlist(&mut self, id: app_core::PlaylistId, cx: &mut Context<Self>) {
        self.current_playlist = Loadable::Loading;
        let catalog = self.services.catalog.clone();
        self.load(
            cx,
            async move { catalog.playlist(id).await },
            |shell, loaded| {
                shell.current_playlist = loaded;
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
        let intent = player_bar_state::reduce(&self.services.player.state(), action);
        let player = self.services.player.clone();
        let step: BoxFuture<'static, ()> = Box::pin(async move {
            let _ = match intent {
                PlayerIntent::Play => player.play().await,
                PlayerIntent::Pause => player.pause().await,
                PlayerIntent::Next => player.next().await,
                PlayerIntent::Previous => player.previous().await,
                PlayerIntent::SetVolume(volume) => player.set_volume(volume).await,
                PlayerIntent::SetShuffle(shuffle) => player.set_shuffle(shuffle).await,
                PlayerIntent::SetRepeat(repeat) => player.set_repeat(repeat).await,
                PlayerIntent::Seek(position) => player.seek(position).await,
            };
        });
        self.run_background_steps(vec![step], cx);
    }

    /// The queue page's own edits, through the same non-blocking path. The pure
    /// `queue_action::reduce` decides whether the action can go anywhere at all (edges,
    /// stale indices), so nothing here has to re-check the queue.
    pub(crate) fn dispatch_queue_action(&mut self, action: QueueAction, cx: &mut Context<Self>) {
        let state = self.services.player.state();
        let Some(intent) = queue_action::reduce(action, state.queue_index, state.queue.len())
        else {
            return;
        };
        let player = self.services.player.clone();
        let step: BoxFuture<'static, ()> = Box::pin(async move {
            let _ = match intent {
                QueueIntent::Remove(index) => player.remove_from_queue(index).await,
                QueueIntent::Move { from, to } => player.move_in_queue(from, to).await,
                QueueIntent::ClearAfterCurrent => player.clear_queue_after_current().await,
                QueueIntent::Jump(index) => player.jump_to(index).await,
            };
        });
        self.run_background_steps(vec![step], cx);
    }

    /// "Play next" / "Add to queue" from a context menu, through the same path.
    pub(crate) fn dispatch_enqueue(
        &mut self,
        tracks: Vec<Track>,
        next: bool,
        cx: &mut Context<Self>,
    ) {
        self.player_error_dismissed = None;
        let player = self.services.player.clone();
        let step: BoxFuture<'static, ()> = Box::pin(async move {
            let _ = if next {
                player.enqueue_next(tracks).await
            } else {
                player.enqueue_last(tracks).await
            };
        });
        self.run_background_steps(vec![step], cx);
    }

    /// Clicking a queue row: start playing that entry.
    pub(crate) fn dispatch_queue_jump(&mut self, index: usize, cx: &mut Context<Self>) {
        self.player_error_dismissed = None;
        self.dispatch_queue_action(QueueAction::Jump(index), cx);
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
        if paste::apply_key(&mut self.search_query, &event.keystroke, clipboard)
            == paste::TextKey::Cancel
        {
            self.search_query.clear();
        }
        self.trigger_search(cx);
    }

    /// The new-playlist dialog's name box: Enter creates, Escape closes.
    pub(crate) fn handle_new_playlist_key(
        &mut self,
        event: &KeyDownEvent,
        clipboard: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(draft) = self.new_playlist.as_mut() else {
            return;
        };
        match paste::apply_key(&mut draft.title, &event.keystroke, clipboard) {
            paste::TextKey::Submit => self.submit_new_playlist(cx),
            paste::TextKey::Cancel => self.cancel_new_playlist(cx),
            paste::TextKey::Changed | paste::TextKey::Ignored => cx.notify(),
        }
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
        if paste::apply_key(&mut self.login_redirect_input, &event.keystroke, clipboard)
            == paste::TextKey::Cancel
        {
            self.login_redirect_input.clear();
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

    /// Whether a text box currently has the focus, so the plain-letter and arrow
    /// shortcuts below stay out of the way of typing.
    fn typing(&self, window: &Window) -> bool {
        self.search_focus.is_focused(window) || self.login_redirect_focus.is_focused(window)
    }

    fn handle_global_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let modifiers = event.keystroke.modifiers;
        let typing = self.typing(window);
        match event.keystroke.key.as_str() {
            "f" if modifiers.control => {
                self.navigate(NavAction::GoSearch, cx);
                self.search_focus.focus(window, cx);
            }
            "q" if modifiers.control => {
                self.navigate(NavAction::GoQueue, cx);
            }
            "space" if !modifiers.modified() && !typing => {
                self.dispatch_player_action(PlayerBarAction::TogglePlayPause, cx);
            }
            "n" if !modifiers.modified() && !typing => {
                self.dispatch_player_action(PlayerBarAction::Next, cx);
            }
            "p" if !modifiers.modified() && !typing => {
                self.dispatch_player_action(PlayerBarAction::Previous, cx);
            }
            "left" if modifiers.alt => {
                self.navigate(NavAction::Back, cx);
            }
            "right" if modifiers.alt => {
                self.navigate(NavAction::Forward, cx);
            }
            "left" if !modifiers.modified() && !typing => {
                self.dispatch_player_action(PlayerBarAction::SeekBy(-SEEK_STEP_SECS), cx);
            }
            "right" if !modifiers.modified() && !typing => {
                self.dispatch_player_action(PlayerBarAction::SeekBy(SEEK_STEP_SECS), cx);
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
        match self.route().clone() {
            Route::Home => self.render_home(theme, cx).into_any_element(),
            Route::Search => self.render_search(theme, window, cx).into_any_element(),
            Route::Collection => self.render_collection(theme, cx).into_any_element(),
            Route::Queue => self.render_queue(theme, cx).into_any_element(),
            Route::Album(_) => self.render_album(theme, cx).into_any_element(),
            Route::Artist(_) => self.render_artist(theme, cx).into_any_element(),
            Route::Playlist(_) => self.render_playlist(theme, cx).into_any_element(),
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
        self.ensure_favorites_loaded(cx);
        // Favorite and playlist-write failures share one error line: both are
        // "something you asked the library to change did not happen".
        let error_line = self
            .favorite_error
            .clone()
            .or_else(|| self.playlist_error.clone())
            .map(|message| {
                div()
                    .px(theme.padding)
                    .pt(theme.gap_small)
                    .text_color(theme.danger)
                    .child(format!("Error: {message}"))
            });
        let menu = self.render_context_menu(&theme, cx);
        let dialog = self.render_dialogs(&theme, window, cx);
        div()
            .id("app-shell")
            .track_focus(&self.root_focus)
            .key_context("AppShell")
            .on_key_down(cx.listener(|this, event, window, cx| {
                this.handle_global_key(event, window, cx);
            }))
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                cx.listener(|this, _event, _window, cx| {
                    this.navigate(NavAction::Back, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Forward),
                cx.listener(|this, _event, _window, cx| {
                    this.navigate(NavAction::Forward, cx);
                }),
            )
            .size_full()
            // `relative` so the context menu and the dialogs, which are absolutely
            // positioned, are placed against the whole window.
            .relative()
            .flex()
            .flex_col()
            .bg(theme.background)
            .text_color(theme.text)
            .children(error_line)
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
            .children(menu)
            .children(dialog)
            .into_any_element()
    }
}
