use std::cell::Cell;
use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use app_actions::{ActionId, Invocation};
use app_core::{
    AlbumDetail, ArtistDetail, BoxFuture, CoreError, HomeSection, ImageId, IntegrationKind,
    IntegrationReport, LoginState, Lyrics, PlayContext, PlayerState, Playlist, PlaylistDetail,
    PlaylistId, RecordedPlay, SearchResults, Services, TrackId,
};
use app_queue::SleepTimer;
use app_settings::{SettingsHub, ThemeChoice};
use gpui::component::scroll::ScrollableElement;
use gpui::{
    AnyElement, App, Bounds, Context, FocusHandle, Focusable, IntoElement, KeyDownEvent,
    MouseButton, MouseMoveEvent, MouseUpEvent, NavigationDirection, Pixels, Render, Rgba,
    ScrollHandle, Styled, Window, WindowAppearance, div, prelude::*,
};

use crate::components::context_menu::OpenMenu;
use crate::components::favorites::FavoriteIds;
use crate::components::sleep_menu::OpenSleepMenu;
use crate::components::speed_menu::OpenSpeedMenu;
use crate::favorite_pending::PendingFavorites;
use crate::history_state::{HistoryTab, HistoryTop};
use crate::inputs::ShellInputs;
use crate::integration_watch;
use crate::keyboard_state::KeyboardEditor;
use crate::loadable::{Loadable, run_through_background};
use crate::login_action::LoginAction;
use crate::nav::{NavAction, NavHistory, Route, reduce as reduce_nav};
use crate::pages::collection::{CollectionData, CollectionTab};
use crate::palette_state::PaletteState;
use crate::player_watch;
use crate::playlist_edit::NewPlaylistDraft;
use crate::queue_persist;
use crate::settings_watch;
use crate::theme::Theme;
use crate::toast::Toast;

/// The whole shell: one entity owns navigation, the services facade and UI-local state,
/// and farms out rendering to per-concern methods defined in sibling files (components/,
/// pages/). Depends only on `app_core::Services` (trait objects), never on a concrete
/// implementation, so it works the same whether the services are fakes or the real thing.
pub struct AppShell {
    pub(crate) root_focus: FocusHandle,
    /// What a `dialog_frame` modal tracks focus with while it is open (D-19): moved
    /// here the moment a confirm dialog with no text box of its own opens, so `Escape`
    /// has something inside the dialog to bubble up from — without it, the window's
    /// focused node stays wherever it was on the page behind the dialog, and an
    /// `on_action::<Escape>` on the overlay itself is never reached.
    pub(crate) dialog_focus: FocusHandle,
    pub(crate) nav: NavHistory,
    pub(crate) services: Services,
    /// The most recent snapshot `player_watch::spawn` received on `Player::subscribe()`
    /// — an `Arc` so that reading it (every render that needs player state) is a
    /// pointer copy, not a deep clone of the queue (F-9: `Player::state()` clones
    /// `queue`/`queue_origins`/`user_queue`, and renders used to call it up to twice
    /// each, several times a second while something plays). `services.player.state()`
    /// remains correct to call — this is just a cache of its own last broadcast, never
    /// out of date by more than one tick.
    pub(crate) latest_player_state: Arc<PlayerState>,
    pub(crate) home: Loadable<Vec<HomeSection>>,
    pub(crate) playlists: Loadable<Vec<Playlist>>,
    /// The shell's four text boxes, all the same `TextInput` component.
    pub(crate) inputs: ShellInputs,
    pub(crate) search_results: Loadable<SearchResults>,
    pub(crate) search_generation: u64,
    /// Whether a fresher query is already running (D15): kept apart from
    /// `search_results` itself so the last results stay on screen — showing a small
    /// "Searching…" line, not blanking the page — while it does.
    pub(crate) search_loading: bool,
    /// Whether the "Show all" link under the capped tracks section (D14) has been
    /// clicked for the query currently on screen; reset once a fresher query's results
    /// land, since a different search has nothing to do with the last one's expansion.
    pub(crate) search_tracks_expanded: bool,
    /// Set on `NavAction::GoSearch` and consumed by the next render (D15): the search
    /// box's own focus needs a real `&mut Window`, which `AppShell::navigate` is never
    /// handed, so the actual `FocusHandle::focus` call happens in `Render::render`.
    pub(crate) focus_search_pending: bool,
    pub(crate) current_album: Loadable<AlbumDetail>,
    pub(crate) current_artist: Loadable<ArtistDetail>,
    pub(crate) current_playlist: Loadable<PlaylistDetail>,
    pub(crate) collection: Loadable<CollectionData>,
    pub(crate) collection_tab: CollectionTab,
    /// Drops a `load_collection` result whose request is no longer the newest — the
    /// same guard `history_generation` gives the history page, needed here now that
    /// entering the page and a favorite change (D4) can both start a fresh load while
    /// an older one is still in flight.
    pub(crate) collection_generation: u64,
    /// The last player error the user dismissed, so it stays hidden until a *different*
    /// error (or none) replaces it — `Player` itself has no "clear the error" method, and
    /// dismissing is a UI-local concern, not a transport action.
    pub(crate) player_error_dismissed: Option<String>,
    pub(crate) cover_cache: HashMap<String, Loadable<PathBuf>>,
    /// A cover-less playlist's mosaic source covers (`components/cover.rs`), fetched
    /// lazily and at most once per playlist id per session.
    pub(crate) playlist_mosaic_cache: HashMap<PlaylistId, Loadable<Vec<ImageId>>>,
    pub(crate) favorite_ids: Loadable<FavoriteIds>,
    /// Drops a `load_favorite_ids` result whose request is no longer the newest —
    /// bumped by `reset_cached_pages` on sign-out, so a retry already in flight for the
    /// old account cannot land after a new one has signed in (D4).
    pub(crate) favorite_ids_generation: u64,
    /// Favorite changes the user has asked for whose call has not come back yet
    /// (`favorite_pending.rs`): what makes a heart flip the moment it is clicked.
    pub(crate) pending_favorites: PendingFavorites,
    /// Failures queued for the kit's toast layer, drained by `render` — the only place
    /// with a `&mut Window` to push them with (`toast.rs`).
    pub(crate) toasts: Vec<Toast>,
    /// The open context menu, if any (`components/context_menu.rs`).
    pub(crate) menu: Option<OpenMenu>,
    pub(crate) new_playlist: Option<NewPlaylistDraft>,
    /// The playlist a delete has been asked for but not yet confirmed: id and name, so
    /// the confirm dialog can name it rather than show the id (D-3).
    pub(crate) pending_delete: Option<(app_core::PlaylistId, String)>,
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
    /// Whether the sign-out confirmation (Settings > Account) is open.
    pub(crate) pending_sign_out: bool,
    /// The My Activity page (`pages/activity.rs`): which month is shown (`None` until
    /// the user steps away from the current one, so the shell's constructor reads no
    /// clock) and that month's loaded top lists.
    pub(crate) activity_month: Option<app_core::ActivityMonth>,
    pub(crate) activity_top: Loadable<HistoryTop>,
    /// Drops a `load_activity` result whose request is no longer the newest — the same
    /// guard `history_generation` gives the history page (D4).
    pub(crate) activity_generation: u64,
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
    /// The local track cache's measured size (D17/phase 22b), same reason as
    /// `cache_usage_bytes`.
    pub(crate) audio_cache_usage_bytes: Option<u64>,
    /// What each desktop integration is doing, kept up to date by `integration_watch`
    /// so the settings page never has to poll the integrations.
    pub(crate) integration_reports: Vec<IntegrationReport>,
    /// The result of the last action on one integration row ("Token saved…", or the
    /// service's own refusal), shown under that row and no other.
    pub(crate) integration_notice: Option<(IntegrationKind, String)>,
    /// The integration whose button is waiting on an HTTP call or a keyring access, so
    /// it can say so.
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
    /// The open command palette (Ctrl+K), if any (`palette_state.rs`).
    pub(crate) palette: Option<PaletteState>,
    /// Which commands have been run from the palette, newest first, so it can offer them
    /// again first. Session-only and never persisted (the brief's own call): it is an
    /// ordering of a list the registry already owns, not a preference.
    pub(crate) palette_recent: Vec<Invocation>,
    /// The Keyboard section's half-finished business: which row is listening for a chord
    /// and which rebinding is waiting on a "Replace" (`keyboard_state.rs`). What the user
    /// settles on goes into the settings; none of this does.
    pub(crate) keyboard: KeyboardEditor,
    /// The Equalizer section's graph: which point the detail panel shows, and which one
    /// a drag is moving (`eq_editor_state.rs`). Session-only, like `keyboard` above.
    pub(crate) eq_editor: crate::eq_editor_state::EqEditorState,
    /// The graph's own focus, so its arrow-key nudge reaches it without taking the
    /// arrow keys away from the seek shortcuts on the rest of the shell — the same
    /// reason `volume_focus` exists.
    pub(crate) eq_graph_focus: FocusHandle,
    /// The selected point's frequency/gain/Q sliders in `point_panel.rs` — one focus
    /// each, the same reason `volume_focus` has its own: so their arrow keys reach
    /// them without taking the plain arrows away from the rest of the shell.
    pub(crate) eq_frequency_focus: FocusHandle,
    pub(crate) eq_gain_focus: FocusHandle,
    pub(crate) eq_q_focus: FocusHandle,
    /// The seek bar's in-flight local preview fraction (D-13), `None` outside a drag —
    /// see `seek_drag_state`'s doc for why a real seek waits for the release.
    pub(crate) seek_drag: Option<f32>,
    /// The seek rail's own screen bounds, written by `seek_row.rs`'s canvas child on
    /// every layout and read back by this shell's window-wide mouse-move/up handlers
    /// (below) to turn a drag that has long since left that thin rail into a fraction —
    /// a plain `on_mouse_move` on the rail itself stops firing the moment the pointer
    /// does (gpui only dispatches one to a hitbox the pointer is still over).
    pub(crate) seek_bar_bounds: Rc<Cell<Bounds<Pixels>>>,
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
        integration_watch::spawn_initial_load(&services, cx);
        settings_watch::spawn(&settings, cx);
        queue_persist::spawn(&services, &settings, cx);
        // One read of the player's state for the shell's whole construction: seeds the
        // cache `player_watch::spawn` updates from here on (see `latest_player_state`),
        // and the Equalizer section's opening profile below, so the knobs shown match
        // what is playing without a second call.
        let initial_player_state = services.player.state();
        let current_output_key = initial_player_state
            .current_output
            .clone()
            .map(|info| info.key);
        let has_profile = current_output_key
            .as_ref()
            .is_some_and(|key| settings.current().output_equalizers.contains_key(key));
        let eq_editor = crate::eq_editor_state::EqEditorState::new(
            app_core::EqEditTarget::initial(current_output_key.as_ref(), has_profile),
        );
        let mut shell = Self {
            root_focus: cx.focus_handle(),
            dialog_focus: cx.focus_handle(),
            nav: NavHistory::default(),
            services,
            latest_player_state: Arc::new(initial_player_state),
            home: Loadable::NotRequested,
            playlists: Loadable::NotRequested,
            inputs: ShellInputs::new(window, cx),
            search_results: Loadable::NotRequested,
            search_generation: 0,
            search_loading: false,
            search_tracks_expanded: false,
            focus_search_pending: false,
            current_album: Loadable::NotRequested,
            current_artist: Loadable::NotRequested,
            current_playlist: Loadable::NotRequested,
            collection: Loadable::NotRequested,
            collection_tab: CollectionTab::default(),
            collection_generation: 0,
            player_error_dismissed: None,
            cover_cache: HashMap::new(),
            playlist_mosaic_cache: HashMap::new(),
            favorite_ids: Loadable::NotRequested,
            favorite_ids_generation: 0,
            pending_favorites: PendingFavorites::default(),
            toasts: Vec::new(),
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
            pending_sign_out: false,
            activity_month: None,
            activity_top: Loadable::NotRequested,
            activity_generation: 0,
            settings,
            settings_error: None,
            settings_save_generation: 0,
            system_appearance,
            theme_override,
            cache_usage_bytes: None,
            audio_cache_usage_bytes: None,
            // Filled in by `integration_watch::spawn_initial_load`, off the UI thread.
            integration_reports: Vec::new(),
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
            palette: None,
            palette_recent: Vec::new(),
            keyboard: KeyboardEditor::default(),
            eq_editor,
            eq_graph_focus: cx.focus_handle(),
            eq_frequency_focus: cx.focus_handle(),
            eq_gain_focus: cx.focus_handle(),
            eq_q_focus: cx.focus_handle(),
            seek_drag: None,
            seek_bar_bounds: Rc::new(Cell::new(Bounds::default())),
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
        let title = crate::window_title::window_title(self.latest_player_state.current_track());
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
        // Always, not only on an actual route change: Ctrl+F while already on the
        // Search page has to refocus the box too (D15), same as the sidebar's click.
        let focus_search = matches!(action, NavAction::GoSearch);
        self.nav = reduce_nav(&self.nav, action);
        let current = self.route().clone();
        if current != previous {
            // Leaving the settings page must not leave a Keyboard row listening: a row
            // that is recording swallows every key, and one left armed on the Home page
            // would look like a dead keyboard.
            self.keyboard.reset();
            match &current {
                Route::Album(id) => self.load_album(id.clone(), cx),
                Route::Artist(id) => self.load_artist(id.clone(), cx),
                Route::Playlist(id) => self.load_playlist(id.clone(), cx),
                // The Collection page is nothing but favorites, so it is the natural place
                // to ask again for an id set whose load ran out of tries.
                Route::Collection => {
                    self.retry_failed_favorites(cx);
                    // D4: re-query every time the page is entered, not only the first
                    // time — `load_collection` keeps the old rows on screen while it does.
                    self.load_collection(cx);
                }
                Route::History => self.refresh_history(cx),
                Route::Activity => self.refresh_activity(cx),
                Route::Home
                | Route::Search
                | Route::Queue
                | Route::Lyrics
                | Route::Settings
                | Route::NowPlaying => {}
            }
        }
        if focus_search {
            self.focus_search_pending = true;
        }
        cx.notify();
    }

    /// Clears every cached page tied to the signed-in account (D4): without this,
    /// signing into a different TIDAL account would keep showing the previous
    /// account's home, playlists, favorites and history until each page happened to
    /// reload some other way. Bumps every generation counter alongside it, so a load
    /// still in flight for the old account cannot land after this and repopulate a
    /// page that is supposed to be empty again.
    fn reset_cached_pages(&mut self) {
        self.home = Loadable::NotRequested;
        self.playlists = Loadable::NotRequested;
        self.favorite_ids = Loadable::NotRequested;
        self.favorite_ids_generation += 1;
        self.history_recent = Loadable::NotRequested;
        self.history_top = Loadable::NotRequested;
        self.history_generation += 1;
        self.activity_top = Loadable::NotRequested;
        self.activity_generation += 1;
        self.collection = Loadable::NotRequested;
        self.collection_generation += 1;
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
    ///
    /// Unlike a page's plain `Loadable`, `search_results` is left alone while the new
    /// query is in flight (D15): `search_loading` carries "a fresher query is
    /// running" on its own, so the last results — and the "No results." / error state
    /// — stay on screen with a small "Searching…" line, rather than the page blanking
    /// to "Loading…" on every pause in typing.
    pub(crate) fn trigger_search(&mut self, cx: &mut Context<Self>) {
        self.search_generation += 1;
        let generation = self.search_generation;
        let query = self.inputs.search_query(cx);
        if query.is_empty() {
            self.search_results = Loadable::NotRequested;
            self.search_loading = false;
            // F10: this runs from an input subscription, which does not itself cause a
            // redraw — without this, stale results from before the box was cleared
            // stayed on screen until some unrelated notify happened to come along.
            cx.notify();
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
                    shell.search_loading = true;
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
                    shell.search_loading = false;
                    // A fresh query's expansion has nothing to do with the last one's.
                    shell.search_tracks_expanded = false;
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
                // Only a real sign-out leaves an account's data behind to clear (D4):
                // Retry/Cancel happen before any page could have cached anything.
                if action == LoginAction::SignOut {
                    self.reset_cached_pages();
                }
                let player_settings = self.services.player_settings.clone();
                let player = self.services.player.clone();
                vec![Box::pin(async move {
                    let _ = session.logout().await;
                    // Privacy/hygiene (D17/phase 22b): nothing cached should outlive
                    // the account it was played under on a shared machine — the
                    // persistent cache and the buffer-ahead spool (F-26) both.
                    let _ = player_settings.clear_audio_cache();
                    let _ = player_settings.clear_spool();
                    // D26: nothing should keep playing, or keep showing as "now
                    // playing", for an account that is no longer signed in.
                    let _ = player
                        .load_queue(Vec::new(), 0, PlayContext::default(), String::new())
                        .await;
                    // `load_queue` itself now keeps the user queue across a new
                    // context (owner decision, phase 34); sign-out is one of the two
                    // things that still empty it outright.
                    let _ = player.clear_user_queue().await;
                })]
            }
        };
        self.run_background_steps(steps, cx);
    }

    /// Signing out is destructive on this computer (it clears the saved tracks and the
    /// queue, D-5) even though the TIDAL account itself is untouched, so it asks first —
    /// `pending_sign_out` is what the confirmation dialog renders from.
    pub(crate) fn ask_sign_out(&mut self, cx: &mut Context<Self>) {
        self.pending_sign_out = true;
        cx.notify();
    }

    pub(crate) fn cancel_sign_out(&mut self, cx: &mut Context<Self>) {
        self.pending_sign_out = false;
        cx.notify();
    }

    pub(crate) fn confirm_sign_out(&mut self, cx: &mut Context<Self>) {
        self.pending_sign_out = false;
        self.dispatch_login_action(LoginAction::SignOut, cx);
    }

    /// The whole window-wide keyboard, resolved through the action registry
    /// (`shortcuts.rs` turns the keystroke into an `app_actions::Shortcut`,
    /// `action_dispatch.rs` runs what it finds). Nothing about which key does what lives
    /// here any more: that is the registry's list, which the palette shows and 7k's
    /// editor will rebind.
    fn handle_global_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // While the palette is open it owns the keyboard: its query box is a text box,
        // its arrows/Enter/Escape are the kit's own, and the only window-wide shortcut
        // that still applies is the one that closes it again.
        if self.palette.is_some() {
            let closes = self
                .action_for_keystroke(&event.keystroke, true)
                .is_some_and(|invocation| invocation.id == ActionId::OpenCommandPalette);
            if closes {
                self.close_palette(window, cx);
            }
            return;
        }
        // While a row of the Keyboard section is listening, the keyboard belongs to it:
        // the key the user is choosing must be recorded, not run (`keyboard_action.rs`).
        if self.take_recorded_keystroke(&event.keystroke, cx) {
            return;
        }
        // Plain-letter and arrow shortcuts stay out of the way of typing.
        let typing = self.inputs.typing(window, cx);
        if self.handle_shortcut(&event.keystroke, typing, window, cx) {
            return;
        }
        // Escape is not a binding of its own: it means "leave the Now Playing view" and
        // nothing anywhere else, so it stays here rather than in the registry.
        if event.keystroke.key == "escape" && matches!(self.route(), Route::NowPlaying) {
            self.toggle_now_playing(cx);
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
        // D15: `navigate` cannot focus the search box itself — it is never handed a
        // `&mut Window` — so it leaves this flag for the next render, the one place
        // that has one, to pick up.
        if self.focus_search_pending {
            self.focus_search_pending = false;
            self.inputs
                .search
                .read(cx)
                .focus_handle(cx)
                .focus(window, cx);
        }
        // The one place with a real `&mut Window`, so the one place a queued failure can
        // actually reach the kit's toast layer (`toast.rs`).
        self.flush_toasts(window, cx);
        // Playlist-write failures stay an inline line: unlike a refused favorite, they sit
        // next to the playlist the user was editing.
        let error_line = self.playlist_error.clone().map(|message| {
            div()
                .px(theme.page_padding)
                .pt(theme.gap_small)
                .text_color(theme.danger)
                .child(format!("Error: {message}"))
        });
        let menu = self.render_context_menu(window, cx);
        let sleep_menu = self.render_sleep_menu(window, cx);
        let speed_menu = self.render_speed_menu(window, cx);
        let palette = self.render_palette(&theme, window, cx);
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
            // D-13: a seek drag is tracked window-wide, not just over the bar's own
            // thin rail — see `seek_bar_bounds`'s doc on why this is the one place that
            // can still see the drag once the pointer has left it.
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _window, cx| {
                if this.seek_drag.is_some() && event.dragging() {
                    let fraction = crate::components::slider::fraction_from_x(
                        this.seek_bar_bounds.get(),
                        event.position.x,
                    );
                    this.move_seek_drag(fraction, cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _event: &MouseUpEvent, _window, cx| {
                    if this.seek_drag.is_some() {
                        this.release_seek_drag(cx);
                    }
                }),
            )
            .size_full()
            .font(crate::theme::root_font())
            .line_height(crate::theme::type_scale::ROOT.line_height)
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
            .children(palette)
            .children(dialog)
            .into_any_element()
    }
}

#[cfg(test)]
mod shell_tests {
    use std::sync::Arc;

    use app_core::SearchResults;
    use app_settings::{MemoryStore, SettingsHub};
    use gpui::base::Root;
    use gpui::{Entity, TestAppContext, WindowAppearance};

    use super::*;

    fn shell(cx: &mut TestAppContext) -> Entity<AppShell> {
        cx.update(|cx| {
            gpui::init(cx);
            crate::theme::set_theme(cx, crate::theme::Theme::dark());
        });
        let services = app_fakes::services();
        let settings = Arc::new(SettingsHub::load(Box::new(MemoryStore::new())));
        let mut built = None;
        cx.add_window_view(|window, cx| {
            let shell = cx.new(|cx| {
                AppShell::new(
                    services,
                    settings,
                    WindowAppearance::Dark,
                    None,
                    None,
                    window,
                    cx,
                )
            });
            built = Some(shell.clone());
            Root::new(shell, window, cx)
        });
        built.expect("the shell entity")
    }

    /// F10: the empty-query branch used to drop `search_results` to `NotRequested`
    /// without a `cx.notify()` — it runs from an input-entity subscription, which does
    /// not itself cause a redraw, so the stale results stayed on screen until some
    /// unrelated notify happened to come along.
    #[gpui::test]
    async fn clearing_the_query_drops_stale_results_and_the_searching_banner(
        cx: &mut TestAppContext,
    ) {
        let shell = shell(cx);
        shell.update(cx, |shell, cx| {
            shell.search_results = Loadable::Ready(SearchResults::default());
            shell.search_loading = true;
            // The box starts empty, so this takes `trigger_search`'s empty-query path.
            shell.trigger_search(cx);
        });

        shell.read_with(cx, |shell, _| {
            assert!(matches!(shell.search_results, Loadable::NotRequested));
            assert!(!shell.search_loading, "the searching banner must drop too");
        });
    }

    /// D4: without this, signing into a different TIDAL account on the same machine
    /// would keep showing whatever the previous account's pages had already loaded.
    /// Calls `reset_cached_pages` directly rather than going through the whole
    /// `SignOut` dispatch: that also touches the (real, fake-backed) player, which is
    /// an unrelated path this test has no business depending on.
    #[gpui::test]
    async fn signing_out_clears_every_cached_page(cx: &mut TestAppContext) {
        let shell = shell(cx);
        shell.update(cx, |shell, _cx| {
            shell.home = Loadable::Ready(Vec::new());
            shell.playlists = Loadable::Ready(Vec::new());
            shell.favorite_ids =
                Loadable::Ready(crate::components::favorites::FavoriteIds::default());
            shell.history_recent = Loadable::Ready(Vec::new());
            shell.history_top = Loadable::Ready(HistoryTop::default());
            shell.activity_top = Loadable::Ready(HistoryTop::default());
            shell.collection = Loadable::Ready(crate::pages::collection::CollectionData {
                favorite_tracks: Vec::new(),
                favorite_albums: Vec::new(),
                favorite_artists: Vec::new(),
                playlists: Vec::new(),
            });
            shell.reset_cached_pages();
        });

        shell.read_with(cx, |shell, _| {
            assert!(matches!(shell.home, Loadable::NotRequested), "home");
            assert!(
                matches!(shell.playlists, Loadable::NotRequested),
                "playlists"
            );
            assert!(
                matches!(shell.favorite_ids, Loadable::NotRequested),
                "favorite_ids"
            );
            assert!(
                matches!(shell.history_recent, Loadable::NotRequested),
                "history_recent"
            );
            assert!(
                matches!(shell.history_top, Loadable::NotRequested),
                "history_top"
            );
            assert!(
                matches!(shell.activity_top, Loadable::NotRequested),
                "activity_top"
            );
            assert!(
                matches!(shell.collection, Loadable::NotRequested),
                "collection"
            );
        });
    }
}
