use app_core::{AlbumDetail, Catalog, Library, Player, Playlist, SearchResults, Track};
use app_fakes::{FakeCatalog, FakeLibrary, FakePlayer};
use gpui::{
    AnyElement, App, Context, FocusHandle, Focusable, IntoElement, KeyDownEvent, Render, Styled,
    Window, div, prelude::*,
};

use crate::nav::{NavAction, Route, reduce as reduce_route};
use crate::player_bar_state::{self, PlayerBarAction, PlayerIntent};
use crate::theme::Theme;

/// The whole shell: one entity owns navigation, the fake services and the player, and
/// farms out rendering to per-concern methods defined in sibling files (components/, pages/).
pub struct AppShell {
    pub(crate) root_focus: FocusHandle,
    pub(crate) route: Route,
    pub(crate) catalog: FakeCatalog,
    pub(crate) library: FakeLibrary,
    pub(crate) player: FakePlayer,
    pub(crate) playlists: Vec<Playlist>,
    pub(crate) search_query: String,
    pub(crate) search_focus: FocusHandle,
    pub(crate) search_results: SearchResults,
    pub(crate) current_album: Option<AlbumDetail>,
}

impl AppShell {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let library = FakeLibrary::new();
        let playlists = pollster::block_on(library.playlists()).unwrap_or_default();
        Self {
            root_focus: cx.focus_handle(),
            route: Route::default(),
            catalog: FakeCatalog,
            library,
            player: FakePlayer::new(),
            playlists,
            search_query: String::new(),
            search_focus: cx.focus_handle(),
            search_results: SearchResults::default(),
            current_album: None,
        }
    }

    pub(crate) fn navigate(&mut self, action: NavAction, cx: &mut Context<Self>) {
        if let NavAction::OpenAlbum(id) = &action {
            self.current_album = pollster::block_on(self.catalog.album(id)).ok();
        }
        self.route = reduce_route(&self.route, action);
        cx.notify();
    }

    pub(crate) fn dispatch_player_action(
        &mut self,
        action: PlayerBarAction,
        cx: &mut Context<Self>,
    ) {
        let intent = player_bar_state::reduce(self.player.state().status, action);
        let _ = match intent {
            PlayerIntent::Play => pollster::block_on(self.player.play()),
            PlayerIntent::Pause => pollster::block_on(self.player.pause()),
            PlayerIntent::Next => pollster::block_on(self.player.next()),
            PlayerIntent::Previous => pollster::block_on(self.player.previous()),
            PlayerIntent::SetVolume(volume) => pollster::block_on(self.player.set_volume(volume)),
        };
        cx.notify();
    }

    pub(crate) fn play_track_now(
        &mut self,
        tracks: Vec<Track>,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        let _ = pollster::block_on(self.player.load_queue(tracks, index));
        let _ = pollster::block_on(self.player.play());
        cx.notify();
    }

    pub(crate) fn handle_search_key(&mut self, event: &KeyDownEvent) {
        let modifiers = event.keystroke.modifiers;
        match event.keystroke.key.as_str() {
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
            pollster::block_on(self.catalog.search(&self.search_query)).unwrap_or_default();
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

    fn render_content(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        match self.route.clone() {
            Route::Home => self.render_home(theme, cx).into_any_element(),
            Route::Search => self.render_search(theme, cx).into_any_element(),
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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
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
                            .child(self.render_content(&theme, cx)),
                    ),
            )
            .child(self.render_player_bar(&theme, cx))
    }
}
