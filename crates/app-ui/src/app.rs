use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use app_core::{
    AlbumDetail, ArtistDetail, BoxFuture, CoreError, HomeSection, ImageId, IntegrationKind,
    IntegrationReport, LoginState, Lyrics, Playlist, PlaylistDetail, PlaylistId, RecordedPlay,
    SearchResults, Services, TrackId,
};
use app_queue::SleepTimer;
use app_settings::{SettingsHub, ThemeChoice};
use gpui::component::scroll::ScrollableElement;
use gpui::{
    AnyElement, App, Context, FocusHandle, Focusable, IntoElement, KeyDownEvent, MouseButton,
    NavigationDirection, Render, Rgba, ScrollHandle, Styled, Window, WindowAppearance, div,
    prelude::*,
};

use crate::components::context_menu::OpenMenu;
use crate::components::favorites::FavoriteIds;
use crate::components::sleep_menu::OpenSleepMenu;
use crate::components::speed_menu::OpenSpeedMenu;
use crate::history_state::{HistoryTab, HistoryTop};
use crate::inputs::ShellInputs;
use crate::integration_watch;
use crate::loadable::{Loadable, run_through_background};
use crate::login_action::LoginAction;
use crate::nav::{NavAction, NavHistory, Route, reduce as reduce_nav};
use crate::pages::collection::{CollectionData, CollectionTab};
use crate::player_bar_state::PlayerBarAction;
use crate::player_watch;
use crate::playlist_edit::NewPlaylistDraft;
use crate::queue_persist;
use crate::settings_watch;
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
    /// The shell's four text boxes, all the same `TextInput` component.
    pub(crate) inputs: ShellInputs,
    pub(crate) search_results: Loadable<SearchResults>,
    pub(crate) search_generation: u64,
    pub(crate) current_album: Loadable<AlbumDetail>,
    pub(crate) current_artist: Loadable<ArtistDetail>,
    pub(crate) current_playlist: Loadable<PlaylistDetail>,
    pub(crate) collection: Loadable<CollectionData>,
    pub(crate) collection_tab: CollectionTab,
    /// The last player error the user dismissed, so it stays hidden until a *different*
    /// error (or none) replaces it — `Player` itself has no "clear the error" method, and
    /// dismissing is a UI-local concern, not a transport action.
    pub(crate) player_error_dismissed: Option<String>,
    pub(crate) cover_cache: HashMap<String, Loadable<PathBuf>>,
    /// A cover-less playlist's mosaic source covers (`components/cover.rs`), fetched
    /// lazily and at most once per playlist id per session.
    pub(crate) playlist_mosaic_cache: HashMap<PlaylistId, Loadable<Vec<ImageId>>>,
    pub(crate) favorite_ids: Loadable<FavoriteIds>,
    pub(crate) favorite_error: Option<String>,
    /// The open context menu, if any (`components/context_menu.rs`).
    pub(crate) menu: Option<OpenMenu>,
    pub(crate) new_playlist: Option<NewPlaylistDraft>,
    /// The playlist a delete has been asked for but not yet confirmed.
    pub(crate) pending_delete: Option<app_core::PlaylistId>,
    pub(crate) playlist_error: Option<String>,
    /// The lyrics panel (`pages/lyrics.rs`): the loaded lyrics, which track they are
    /// for, and the auto-scroll's state.
    pub(crate) lyrics: Loadable<Option<Lyrics>>,
    pub(crate) lyrics_for: Option<TrackId>,
    pub(crate) lyrics_scroll: ScrollHandle,
    /// The eased scroll offset, in pixels (negative = scrolled down), kept here rather
    /// than read back from `lyrics_scroll` so one frame's ease continues from the last.
    pub(crate) lyrics_offset: f32,
    /// Until when auto-scrolling stays out of the way after a manual scroll.
    pub(crate) lyrics_manual_until: Option<std::time::Instant>,
    /// The history page (`pages/history.rs`): which tab, the page, and each tab's loaded
    /// data. `history_generation` drops a query whose result lands after a newer one's.
    /// The filter text lives in `inputs.history_filter`, like every other text box.
    pub(crate) history_tab: HistoryTab,
    pub(crate) history_page: u32,
    pub(crate) history_generation: u64,
    pub(crate) history_recent: Loadable<Vec<RecordedPlay>>,
    pub(crate) history_top: Loadable<HistoryTop>,
    /// Whether the "clear the whole history" confirmation is open.
    pub(crate) pending_history_clear: bool,
    /// The My Activity page (`pages/activity.rs`): which month is shown (`None` until
    /// the user steps away from the current one, so the shell's constructor reads no
    /// clock) and that month's loaded top lists.
    pub(crate) activity_month: Option<app_core::ActivityMonth>,
    pub(crate) activity_top: Loadable<HistoryTop>,
    /// The persisted settings, shared with the theme and the player. The settings page
    /// edits them through `AppShell::edit_settings`, never directly.
    pub(crate) settings: Arc<SettingsHub>,
    /// The last save failure, shown on the settings page.
    pub(crate) settings_error: Option<String>,
    /// Bumped per edit so only the newest debounced save actually writes.
    pub(crate) settings_save_generation: u64,
    /// The system's own light/dark preference, so `ThemeChoice::System` has something
    /// to follow after an override has been set and cleared again.
    pub(crate) system_appearance: WindowAppearance,
    /// `--theme`'s forced palette, which outranks the saved choice for as long as the
    /// process runs. Kept here because every settings edit re-applies the theme, and
    /// without it the first edit of a run would silently undo the flag.
    pub(crate) theme_override: Option<ThemeChoice>,
    /// The image cache's measured size, kept until something invalidates it (walking
    /// the cache directory on every repaint would be silly).
    pub(crate) cache_usage_bytes: Option<u64>,
    /// What each desktop integration is doing, kept up to date by `integration_watch`
    /// so the settings page never has to poll the integrations.
    pub(crate) integration_reports: Vec<IntegrationReport>,
    /// The result of the last action on one integration row ("Token saved…", or the
    /// service's own refusal), shown under that row and no other.
    pub(crate) integration_notice: Option<(IntegrationKind, String)>,
    /// The integration whose button is waiting on an HTTP call, so it can say so.
    pub(crate) integration_busy: Option<IntegrationKind>,
    /// The Last.fm authorisation URL, between "Connect" and "I have authorized".
    pub(crate) lastfm_authorize_url: Option<String>,
    /// The window title last written with `Window::set_window_title`, so `render` only
    /// calls it again when the track actually changes rather than on every repaint.
    pub(crate) window_title_shown: String,
    /// The Now Playing view's right panel (`pages/now_playing/`): hidden with its own
    /// header button, session-only (not persisted — only the chosen *tab* is).
    pub(crate) now_playing_panel_hidden: bool,
    /// The background colour computed per cover file path (`pages::now_playing::color`),
    /// cached the same way `cover_cache` caches a decoded cover's local path.
    pub(crate) now_playing_color_cache: HashMap<PathBuf, Loadable<Rgba>>,
    /// The volume slider's own focus, so Up/Down (and Shift+Up/Down) reach it without
    /// taking the arrow keys away from the seek shortcuts on the rest of the shell.
    pub(crate) volume_focus: FocusHandle,
    /// Where the slider was before the mute button silenced it, so unmuting goes back
    /// there (`volume_action::toggle_mute`). Session-only: what gets persisted is the
    /// position itself, and a muted app that remembers being muted is a support ticket.
    pub(crate) volume_before_mute: Option<f32>,
    /// Bumped per volume change so only the newest debounced settings commit lands.
    pub(crate) volume_commit_generation: u64,
    /// The sleep timer (`app_queue::SleepTimer`), driven by `sleep_state.rs`. Session
    /// state on purpose: a timer that survived a restart would silence a fresh session
    /// for a reason the user could no longer see.
    pub(crate) sleep: SleepTimer,
    /// The open sleep menu, if any (`components/sleep_menu.rs`) — the player bar's and
    /// the Now Playing view's sleep buttons both open this one.
    pub(crate) sleep_menu: Option<OpenSleepMenu>,
    /// Bumped per arm/cancel so only the newest sleep ticker loop keeps polling.
    pub(crate) sleep_generation: u64,
    /// The open playback-speed menu, if any (`components/speed_menu.rs`) — the player
    /// bar's and the Now Playing view's speed buttons both open this one. The speed
    /// itself is not kept here: it is playback state, read off the player.
    pub(crate) speed_menu: Option<OpenSpeedMenu>,
}

impl AppShell {
    /// `system_appearance` is the desktop's own light/dark setting, which the window
    /// reports; the shell keeps it so `ThemeChoice::System` stays meaningful.
    /// `theme_override` is `--theme`'s forced palette, or `None` to follow the setting.
    pub fn new(
        services: Services,
        settings: Arc<SettingsHub>,
        system_appearance: WindowAppearance,
        theme_override: Option<ThemeChoice>,
        initial_nav: Option<NavAction>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        player_watch::spawn(&services, cx);
        integration_watch::spawn(&services, cx);
        // Read once now, so the settings page shows the real statuses the first time it
        // is opened rather than waiting for the first change.
        let reports = services.integrations.reports();
        settings_watch::spawn(&settings, cx);
        queue_persist::spawn(&services, &settings, cx);
        let mut shell = Self {
            root_focus: cx.focus_handle(),
            nav: NavHistory::default(),
            services,
            home: Loadable::NotRequested,
            playlists: Loadable::NotRequested,
            inputs: ShellInputs::new(window, cx),
            search_results: Loadable::NotRequested,
            search_generation: 0,
            current_album: Loadable::NotRequested,
            current_artist: Loadable::NotRequested,
            current_playlist: Loadable::NotRequested,
            collection: Loadable::NotRequested,
            collection_tab: CollectionTab::default(),
            player_error_dismissed: None,
            cover_cache: HashMap::new(),
            playlist_mosaic_cache: HashMap::new(),
            favorite_ids: Loadable::NotRequested,
            favorite_error: None,
            menu: None,
            new_playlist: None,
            pending_delete: None,
            playlist_error: None,
            lyrics: Loadable::NotRequested,
            lyrics_for: None,
            lyrics_scroll: ScrollHandle::new(),
            lyrics_offset: 0.0,
            lyrics_manual_until: None,
            history_tab: HistoryTab::default(),
            history_page: 0,
            history_generation: 0,
            history_recent: Loadable::NotRequested,
            history_top: Loadable::NotRequested,
            pending_history_clear: false,
            activity_month: None,
            activity_top: Loadable::NotRequested,
            settings,
            settings_error: None,
            settings_save_generation: 0,
            system_appearance,
            theme_override,
            cache_usage_bytes: None,
            integration_reports: reports,
            integration_notice: None,
            integration_busy: None,
            lastfm_authorize_url: None,
            window_title_shown: crate::APP_NAME.to_string(),
            now_playing_panel_hidden: false,
            now_playing_color_cache: HashMap::new(),
            volume_focus: cx.focus_handle(),
            volume_before_mute: None,
            volume_commit_generation: 0,
            sleep: SleepTimer::new(),
            sleep_menu: None,
            sleep_generation: 0,
            speed_menu: None,
        };
        if let Some(action) = initial_nav {
            shell.navigate(action, cx);
        }
        shell
    }

    /// `Window::set_window_title` is a real platform call (an X11/Wayland round trip),
    /// so this only makes it when the title actually needs to change — not on every one
    /// of `render`'s many unrelated repaints (hover, scroll, a timer tick).
    fn sync_window_title(&mut self, window: &mut Window) {
        let title = crate::window_title::window_title(self.services.player.state().current_track());
        if title != self.window_title_shown {
            window.set_window_title(&title);
            self.window_title_shown = title;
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
                Route::Home
                | Route::Search
                | Route::Collection
                | Route::Queue
                | Route::Lyrics
                | Route::History
                | Route::Activity
                | Route::Settings
                | Route::NowPlaying => {}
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

    /// Debounces ~250ms after the last keystroke before calling `Catalog::search`,
    /// and ignores the response if a newer search started in the meantime (a
    /// `search_generation` counter bumped on every keystroke, captured here and
    /// checked both before firing the request and before applying its result).
    pub(crate) fn trigger_search(&mut self, cx: &mut Context<Self>) {
        self.search_generation += 1;
        let generation = self.search_generation;
        let query = self.inputs.search_query(cx);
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
                let input = self.inputs.login_redirect.clone();
                let url = input.read(cx).value().trim().to_string();
                crate::inputs::update_in_window(cx, |window, cx| {
                    input.update(cx, |input, cx| input.clean(window, cx));
                });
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

    fn handle_global_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let modifiers = event.keystroke.modifiers;
        // Plain-letter and arrow shortcuts stay out of the way of typing.
        let typing = self.inputs.typing(window, cx);
        match event.keystroke.key.as_str() {
            "f" if modifiers.control => {
                self.navigate(NavAction::GoSearch, cx);
                self.inputs
                    .search
                    .read(cx)
                    .focus_handle(cx)
                    .focus(window, cx);
            }
            "q" if modifiers.control => {
                self.navigate(NavAction::GoQueue, cx);
            }
            // Ctrl+, is the settings shortcut on every desktop platform.
            "," if modifiers.control => {
                self.navigate(NavAction::GoSettings, cx);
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
            "l" if !modifiers.modified() && !typing => {
                self.toggle_lyrics(cx);
            }
            "f" if crate::pages::now_playing::now_playing_shortcut_should_fire(
                "f",
                modifiers.modified(),
                typing,
            ) =>
            {
                self.toggle_now_playing(cx);
            }
            "escape" if matches!(self.route(), Route::NowPlaying) => {
                self.toggle_now_playing(cx);
            }
            // Real OS fullscreen, independent of the Now Playing overlay — a function
            // key, never part of typed text, so no `typing` guard.
            "f11" => {
                window.toggle_fullscreen();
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

    /// `window` is only here for the lyrics panel, which asks for the next animation
    /// frame while its auto-scroll is still easing.
    ///
    /// Times the whole page element tree build (`RUST_LOG=app_ui=debug`): this runs on
    /// every repaint the route causes, including the player bar's once-a-second
    /// position tick (`player_watch.rs` notifies the whole shell, not just the bar), so
    /// a page that builds every row unconditionally shows up here as a per-tick cost
    /// that scales with the row count rather than with what is actually visible.
    fn render_content(
        &mut self,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let route = self.route().clone();
        let started = std::time::Instant::now();
        let element = match route.clone() {
            Route::Home => self.render_home(theme, cx).into_any_element(),
            Route::Search => self.render_search(theme, cx).into_any_element(),
            Route::Collection => self.render_collection(theme, window, cx).into_any_element(),
            Route::Queue => self.render_queue(theme, window, cx).into_any_element(),
            Route::Lyrics => self.render_lyrics(theme, window, cx).into_any_element(),
            Route::NowPlaying => self
                .render_now_playing(theme, window, cx)
                .into_any_element(),
            Route::History => self.render_history(theme, window, cx).into_any_element(),
            Route::Activity => self.render_activity(theme, cx).into_any_element(),
            Route::Settings => self.render_settings(theme, cx).into_any_element(),
            Route::Album(_) => self.render_album(theme, window, cx).into_any_element(),
            Route::Artist(_) => self.render_artist(theme, cx).into_any_element(),
            Route::Playlist(_) => self.render_playlist(theme, window, cx).into_any_element(),
        };
        tracing::debug!(
            target: "app_ui::render",
            ?route,
            elapsed_us = started.elapsed().as_micros(),
            "built page content element tree"
        );
        element
    }
}

/// The box every page renders into. It scrolls the page as a whole — except for routes
/// whose own content brings its own scroll: the lyrics panel (a full-height view that
/// scrolls its own line list) and the track-list pages, whose virtualized list needs a
/// definite height to size its viewport from and scrolls its header along with its rows
/// (see `components::track_list::virtual_list`'s doc). Nesting a second scroller around
/// either would leave the inner one with no definite height to scroll within.
///
/// `min_w(0)` on top of `flex_1()` matters as much as `min_h(0)` does for vertical
/// scrolling: this is a flex item in the sidebar/content *row*, so without it its
/// automatic minimum width defaults to its content's min-content size rather than 0 —
/// a page whose rows have several fixed-width, non-shrinking columns (heart, quality,
/// duration, per-row buttons, the menu button) would otherwise force this box, and with
/// it the whole window's content, wider than the space actually next to the sidebar.
/// That is what cut off the queue page's quality pill/duration/buttons at narrower
/// widths: nothing bounded the row to the area the sidebar left it.
fn content_area(route: Route, content: AnyElement) -> AnyElement {
    let area = div()
        .id("content-area")
        .flex_1()
        .min_h(gpui::px(0.0))
        .min_w(gpui::px(0.0));
    match route {
        Route::Lyrics
        | Route::Playlist(_)
        | Route::Album(_)
        | Route::Collection
        | Route::History
        | Route::Queue => area.child(content).into_any_element(),
        _ => area
            .overflow_y_scrollbar()
            .child(content)
            .into_any_element(),
    }
}

impl Focusable for AppShell {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.root_focus.clone()
    }
}

impl Render for AppShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_window_title(window);
        let theme = *cx.global::<Theme>();
        if !matches!(self.services.session.state(), LoginState::LoggedIn { .. }) {
            return self.render_login(&theme, cx).into_any_element();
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
        let menu = self.render_context_menu(window, cx);
        let sleep_menu = self.render_sleep_menu(window, cx);
        let speed_menu = self.render_speed_menu(window, cx);
        let dialog = self.render_dialogs(&theme, window, cx);
        // The Now Playing view covers the sidebar and the page area (the player bar
        // stays below either way) — a structural swap of this whole row, not a route
        // threaded through `content_area`, which only ever replaces the page area.
        let main_row = if matches!(self.route(), Route::NowPlaying) {
            self.render_now_playing(&theme, window, cx)
                .into_any_element()
        } else {
            let route = self.route().clone();
            let content = self.render_content(&theme, window, cx);
            div()
                .flex()
                .flex_row()
                .flex_1()
                .min_h(gpui::px(0.0))
                .child(self.render_sidebar(&theme, cx))
                .child(content_area(route, content))
                .into_any_element()
        };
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
            .child(main_row)
            .child(self.render_player_bar(&theme, window, cx))
            .children(menu)
            .children(sleep_menu)
            .children(speed_menu)
            .children(dialog)
            .into_any_element()
    }
}
