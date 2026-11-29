use gpui::component::input::{InputEvent, InputState};
use gpui::{App, AppContext, Context, Entity, Focusable, Window};

use crate::app::AppShell;
use crate::login_action::LoginAction;

/// The shell's one-line text boxes, all of them the kit's `InputState`.
///
/// Kept in one struct (rather than one more `AppShell` field each) puts the "is the
/// user typing?" check — which every plain-letter shortcut depends on — in one place.
pub(crate) struct ShellInputs {
    pub(crate) search: Entity<InputState>,
    pub(crate) login_redirect: Entity<InputState>,
    pub(crate) new_playlist: Entity<InputState>,
    /// The ListenBrainz user token, masked: a secret the user pastes in.
    pub(crate) listenbrainz_token: Entity<InputState>,
    /// The history page's "filter by title, artist or album" box.
    pub(crate) history_filter: Entity<InputState>,
}

impl ShellInputs {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<AppShell>) -> Self {
        // `clean_on_escape` gives the search and history filter boxes "Escape clears"
        // for free: the kit's own `InputState::escape` handles it internally (and
        // still emits `InputEvent::Change`, which is all `trigger_search`/
        // `reload_history_filter` need), so there is nothing left for us to wire.
        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Search tracks, albums, artists…")
                .clean_on_escape()
        });
        let login_redirect = cx.new(|cx| InputState::new(window, cx).placeholder("https://…"));
        let new_playlist = cx.new(|cx| InputState::new(window, cx).placeholder("Playlist name"));
        let history_filter = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Filter by title, artist or album…")
                .clean_on_escape()
        });
        let listenbrainz_token = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder("Paste your ListenBrainz user token")
                .clean_on_escape()
        });

        // The search box keeps its debounce: `trigger_search` is the same 250 ms
        // generation-counted path it always used, now driven by `InputEvent::Change`.
        cx.subscribe(&search, |shell, _input, event, cx| match event {
            InputEvent::Change | InputEvent::PressEnter { .. } => shell.trigger_search(cx),
            _ => {}
        })
        .detach();

        cx.subscribe(&login_redirect, |shell, _input, event, cx| {
            if let InputEvent::PressEnter { .. } = event {
                shell.dispatch_login_action(LoginAction::SubmitRedirectUrl, cx);
            }
        })
        .detach();

        // Enter checks the token, which is the same thing the button does: a pasted
        // secret should not need a mouse.
        cx.subscribe(&listenbrainz_token, |shell, _input, event, cx| {
            if let InputEvent::PressEnter { .. } = event {
                shell.check_listenbrainz_token(cx);
            }
        })
        .detach();

        cx.subscribe(&new_playlist, |shell, _input, event, cx| {
            if let InputEvent::PressEnter { .. } = event {
                shell.submit_new_playlist(cx);
            }
        })
        .detach();

        // The filter is a local SQLite read, so there is nothing to debounce: every
        // change re-runs the query, with `reload_history_filter`'s generation counter
        // guarding against two reads finishing out of order.
        cx.subscribe(&history_filter, |shell, _input, event, cx| match event {
            InputEvent::Change | InputEvent::PressEnter { .. } => shell.reload_history_filter(cx),
            _ => {}
        })
        .detach();

        Self {
            search,
            login_redirect,
            new_playlist,
            listenbrainz_token,
            history_filter,
        }
    }

    /// Whether any of the boxes has the focus, so the plain-letter and arrow shortcuts
    /// (Space, N, P, L, Left/Right) stay out of the way of typing.
    pub(crate) fn typing(&self, window: &Window, cx: &App) -> bool {
        [
            &self.search,
            &self.login_redirect,
            &self.new_playlist,
            &self.listenbrainz_token,
            &self.history_filter,
        ]
        .iter()
        .any(|input| input.read(cx).focus_handle(cx).is_focused(window))
    }

    pub(crate) fn search_query(&self, cx: &App) -> String {
        self.search.read(cx).value().trim().to_string()
    }

    pub(crate) fn history_filter_text(&self, cx: &App) -> String {
        self.history_filter.read(cx).value().trim().to_string()
    }
}

/// Runs `f` against Dunlin's one window, for an `InputState` method (`set_value`,
/// `clean`, ...) that needs `&mut Window` from a context that has none — a
/// `cx.spawn` background-task callback or a `cx.subscribe` handler, neither of which
/// gpui ever hands a window. Dunlin opens exactly one window, so its own registry
/// (`App::windows`) is always enough to find it; this adds no state of our own.
pub(crate) fn update_in_window(cx: &mut App, f: impl FnOnce(&mut Window, &mut App)) {
    if let Some(handle) = cx.windows().first().copied() {
        let _ = handle.update(cx, |_, window, cx| f(window, cx));
    }
}
