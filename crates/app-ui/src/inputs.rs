use gpui::{App, AppContext, Context, Entity, Window};

use crate::app::AppShell;
use crate::components::text_input::{TextInput, TextInputEvent};
use crate::login_action::LoginAction;

/// The shell's one-line text boxes, all of them the same `TextInput` component.
///
/// They used to be `String` fields on `AppShell` with their own `on_key_down` handlers;
/// now the component owns the text, the caret and the selection, and the shell only
/// reacts to the events it actually cares about. Keeping them in one struct (rather than
/// one more `AppShell` field each) also puts the "is the user typing?" check — which
/// every plain-letter shortcut depends on — in one place.
pub(crate) struct ShellInputs {
    pub(crate) search: Entity<TextInput>,
    pub(crate) login_redirect: Entity<TextInput>,
    pub(crate) new_playlist: Entity<TextInput>,
    /// The ListenBrainz user token, masked: a secret the user pastes in, which is why
    /// `TextInput::masked` (3b built it for this) also refuses Copy and Cut.
    pub(crate) listenbrainz_token: Entity<TextInput>,
    /// The history page's "filter by title, artist or album" box.
    pub(crate) history_filter: Entity<TextInput>,
}

impl ShellInputs {
    pub(crate) fn new(cx: &mut Context<AppShell>) -> Self {
        let search = cx.new(|cx| {
            TextInput::new("search-input", cx).with_placeholder("Search tracks, albums, artists…")
        });
        let login_redirect =
            cx.new(|cx| TextInput::new("redirect-url-input", cx).with_placeholder("https://…"));
        let new_playlist =
            cx.new(|cx| TextInput::new("new-playlist-name", cx).with_placeholder("Playlist name"));
        let history_filter = cx.new(|cx| {
            TextInput::new("history-filter", cx)
                .with_placeholder("Filter by title, artist or album…")
        });

        // The search box keeps its debounce: `trigger_search` is the same 250 ms
        // generation-counted path it always used, now driven by the component's
        // `Changed` instead of by a key handler.
        cx.subscribe(&search, |shell, input, event, cx| match event {
            TextInputEvent::Changed(_) | TextInputEvent::Submitted(_) => shell.trigger_search(cx),
            TextInputEvent::Cancelled => {
                input.update(cx, |input, cx| input.clear(cx));
                shell.trigger_search(cx);
            }
        })
        .detach();

        cx.subscribe(&login_redirect, |shell, input, event, cx| match event {
            TextInputEvent::Submitted(_) => {
                shell.dispatch_login_action(LoginAction::SubmitRedirectUrl, cx)
            }
            TextInputEvent::Cancelled => input.update(cx, |input, cx| input.clear(cx)),
            TextInputEvent::Changed(_) => cx.notify(),
        })
        .detach();

        let listenbrainz_token = cx.new(|cx| {
            TextInput::new("listenbrainz-token-input", cx)
                .masked()
                .with_placeholder("Paste your ListenBrainz user token")
        });
        // Enter checks the token, which is the same thing the button does: a pasted
        // secret should not need a mouse.
        cx.subscribe(&listenbrainz_token, |shell, input, event, cx| match event {
            TextInputEvent::Submitted(_) => shell.check_listenbrainz_token(cx),
            TextInputEvent::Cancelled => input.update(cx, |input, cx| input.clear(cx)),
            TextInputEvent::Changed(_) => cx.notify(),
        })
        .detach();

        cx.subscribe(&new_playlist, |shell, _input, event, cx| match event {
            TextInputEvent::Submitted(_) => shell.submit_new_playlist(cx),
            TextInputEvent::Cancelled => shell.cancel_new_playlist(cx),
            TextInputEvent::Changed(_) => cx.notify(),
        })
        .detach();

        // The filter is a local SQLite read, so there is nothing to debounce: every
        // change re-runs the query, with `reload_history_filter`'s generation counter
        // guarding against two reads finishing out of order.
        cx.subscribe(&history_filter, |shell, input, event, cx| match event {
            TextInputEvent::Changed(_) | TextInputEvent::Submitted(_) => {
                shell.reload_history_filter(cx)
            }
            TextInputEvent::Cancelled => {
                input.update(cx, |input, cx| input.clear(cx));
                shell.reload_history_filter(cx);
            }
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
        .any(|input| input.read(cx).is_focused(window))
    }

    pub(crate) fn search_query(&self, cx: &App) -> String {
        self.search.read(cx).text().trim().to_string()
    }

    pub(crate) fn history_filter_text(&self, cx: &App) -> String {
        self.history_filter.read(cx).text().trim().to_string()
    }
}
