use std::time::Duration;

use app_actions::{ActionEntry, Candidate, Invocation, entries, rank};
use app_core::{Album, Artist, Playlist, SearchResults, Track};
use gpui::component::command::CommandState;
use gpui::{AppContext, Context, Entity, Focusable, SharedString, Window};

use crate::app::AppShell;
use crate::loadable::{Loadable, run_through_background};

/// How long after the last keystroke the catalog is asked. The same 250 ms (and the same
/// generation-counter shape) the search page's box uses: a palette that fires a TIDAL
/// search per character would be a different kind of app.
const SEARCH_DEBOUNCE: Duration = Duration::from_millis(250);

/// How many catalog rows of each kind the palette offers. The palette is a shortcut, not
/// the search page: five tracks and three of everything else fit next to the actions
/// without pushing them off the list. "Search" (Ctrl+F) is one row away for the rest.
const TRACK_ROWS: usize = 5;
const OTHER_ROWS: usize = 3;

/// How many action rows a non-empty query keeps. With nothing typed the whole registry
/// is listed (it doubles as the app's shortcut reference); once the user is typing, the
/// tail of a fuzzy match is noise.
const ACTION_ROWS: usize = 12;

/// How many commands the palette remembers, in this session only. Deliberately not
/// persisted: a palette is a fast path, and which actions it offers first is not
/// something worth writing to the settings file (phase 7j's brief).
const RECENT_ROWS: usize = 4;

/// The open palette: the kit's own [`CommandState`] (query, selection, scrolling) plus
/// what we add to it — the query as we last saw it, and the catalog's answer to it.
pub(crate) struct PaletteState {
    pub(crate) command: Entity<CommandState>,
    pub(crate) query: String,
    /// `NotRequested` until the user types something; a `Loadable` so the kit's spinner
    /// and an error line have something to read.
    pub(crate) results: Loadable<SearchResults>,
    /// Bumped per keystroke so only the newest debounced search lands.
    pub(crate) generation: u64,
}

/// One row the palette can run.
#[derive(Debug, Clone)]
pub(crate) enum PaletteRow {
    Action(ActionEntry),
    Track(Track),
    Album(Album),
    Artist(Artist),
    Playlist(Playlist),
}

/// A titled group of rows, in the order the palette shows them.
pub(crate) struct PaletteSection {
    pub(crate) heading: SharedString,
    pub(crate) rows: Vec<PaletteRow>,
}

impl AppShell {
    /// Ctrl+K: open the palette, or close it if it is already open.
    pub(crate) fn toggle_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        } else {
            self.open_palette(window, cx);
        }
    }

    pub(crate) fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // One overlay at a time: the palette covers the window, so anything already open
        // behind it would only be in the way.
        self.menu = None;
        self.sleep_menu = None;
        self.speed_menu = None;
        let command = cx.new(|cx| CommandState::new(window, cx));
        command.update(cx, |state, cx| state.focus(window, cx));
        self.palette = Some(PaletteState {
            command,
            query: String::new(),
            results: Loadable::NotRequested,
            generation: 0,
        });
        cx.notify();
    }

    pub(crate) fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette = None;
        // The shell takes the keyboard back, so the window-wide shortcuts work again
        // straight away rather than after the next click.
        self.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// The palette's query changed: remember it, and ask the catalog about it once the
    /// typing settles. Actions are matched locally on every keystroke (a pure function
    /// over 60-odd rows); only the network call waits.
    pub(crate) fn palette_query_changed(&mut self, query: String, cx: &mut Context<Self>) {
        let Some(palette) = self.palette.as_mut() else {
            return;
        };
        let query = query.trim().to_string();
        if palette.query == query {
            return;
        }
        palette.query = query.clone();
        palette.generation += 1;
        let generation = palette.generation;
        if query.is_empty() {
            palette.results = Loadable::NotRequested;
            cx.notify();
            return;
        }

        let runtime = self.services.background.clone();
        let catalog = self.services.catalog.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SEARCH_DEBOUNCE).await;
            let still_current = this
                .update(cx, |shell, cx| {
                    let current = shell
                        .palette
                        .as_ref()
                        .is_some_and(|palette| palette.generation == generation);
                    if current {
                        if let Some(palette) = shell.palette.as_mut() {
                            palette.results = Loadable::Loading;
                        }
                        cx.notify();
                    }
                    current
                })
                .unwrap_or(false);
            if !still_current {
                return;
            }
            let result =
                run_through_background(runtime, async move { catalog.search(query).await }).await;
            let _ = this.update(cx, |shell, cx| {
                if let Some(palette) = shell.palette.as_mut()
                    && palette.generation == generation
                {
                    palette.results = Loadable::from_result(result);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Every section the palette shows right now: the actions the query matches, then
    /// whatever the catalog found. Pure apart from reading the shell, so what the user
    /// sees is decided in one place and the renderer only draws it.
    pub(crate) fn palette_sections(&self) -> Vec<PaletteSection> {
        let query = self
            .palette
            .as_ref()
            .map(|palette| palette.query.clone())
            .unwrap_or_default();
        let mut sections = vec![PaletteSection {
            heading: SharedString::from(if query.is_empty() {
                "Commands"
            } else {
                "Matching commands"
            }),
            rows: self
                .palette_actions(&query)
                .into_iter()
                .map(PaletteRow::Action)
                .collect(),
        }];
        sections.extend(self.palette_catalog_sections(&query));
        sections.retain(|section| !section.rows.is_empty());
        sections
    }

    /// The action rows: fuzzy-ranked against the query, or the whole registry (recently
    /// used first) with nothing typed.
    fn palette_actions(&self, query: &str) -> Vec<ActionEntry> {
        let rows = entries(&self.action_context());
        if query.is_empty() {
            return self.recent_first(rows);
        }
        let candidates: Vec<Candidate<'_>> = rows
            .iter()
            .map(|row| Candidate::with_keywords(&row.label, row.keywords))
            .collect();
        rank(query, &candidates)
            .into_iter()
            .take(ACTION_ROWS)
            .map(|hit| rows[hit.index].clone())
            .collect()
    }

    /// The commands run from the palette this session, newest first, then everything
    /// else in registry order. Nothing is dropped: the list is reordered, not filtered.
    fn recent_first(&self, rows: Vec<ActionEntry>) -> Vec<ActionEntry> {
        let recent: Vec<&Invocation> = self.palette_recent.iter().take(RECENT_ROWS).collect();
        let mut ordered: Vec<ActionEntry> = recent
            .iter()
            .filter_map(|wanted| rows.iter().find(|row| row.invocation == **wanted).cloned())
            .collect();
        ordered.extend(
            rows.into_iter()
                .filter(|row| !recent.iter().any(|wanted| row.invocation == **wanted)),
        );
        ordered
    }

    /// Tracks, albums and artists from the catalog's answer, and playlists matched by
    /// name against the ones already loaded in the sidebar — `Catalog::search` has no
    /// playlist results of its own, and the user's own playlists are what "open my
    /// playlist by name" means.
    fn palette_catalog_sections(&self, query: &str) -> Vec<PaletteSection> {
        if query.is_empty() {
            return Vec::new();
        }
        let mut sections = Vec::new();
        if let Some(results) = self
            .palette
            .as_ref()
            .and_then(|palette| palette.results.value())
        {
            sections.push(PaletteSection {
                heading: SharedString::from("Tracks"),
                rows: results
                    .tracks
                    .iter()
                    .take(TRACK_ROWS)
                    .cloned()
                    .map(PaletteRow::Track)
                    .collect(),
            });
            sections.push(PaletteSection {
                heading: SharedString::from("Albums"),
                rows: results
                    .albums
                    .iter()
                    .take(OTHER_ROWS)
                    .cloned()
                    .map(PaletteRow::Album)
                    .collect(),
            });
            sections.push(PaletteSection {
                heading: SharedString::from("Artists"),
                rows: results
                    .artists
                    .iter()
                    .take(OTHER_ROWS)
                    .cloned()
                    .map(PaletteRow::Artist)
                    .collect(),
            });
        }
        sections.push(PaletteSection {
            heading: SharedString::from("Playlists"),
            rows: self.matching_playlists(query),
        });
        sections
    }

    /// The sidebar's playlists the query matches, through the same ranking the actions
    /// use — they are already in memory, so this needs no network call and no debounce.
    fn matching_playlists(&self, query: &str) -> Vec<PaletteRow> {
        let Some(playlists) = self.playlists.value() else {
            return Vec::new();
        };
        let candidates: Vec<Candidate<'_>> = playlists
            .iter()
            .map(|playlist| Candidate::new(playlist.name.as_str()))
            .collect();
        rank(query, &candidates)
            .into_iter()
            .take(OTHER_ROWS)
            .map(|hit| PaletteRow::Playlist(playlists[hit.index].clone()))
            .collect()
    }

    /// Remembers an invocation as recently used, newest first and once only.
    pub(crate) fn remember_palette_command(&mut self, invocation: Invocation) {
        self.palette_recent
            .retain(|remembered| *remembered != invocation);
        self.palette_recent.insert(0, invocation);
        self.palette_recent.truncate(RECENT_ROWS);
    }
}
