use app_actions::{ActionEntry, Shortcut};
use gpui::component::Disableable;
use gpui::component::IndexPath;
use gpui::component::command::{Command, CommandGroup, CommandItem};
use gpui::{
    AnyElement, Context, IntoElement, MouseButton, SharedString, Styled, Window, div, prelude::*,
};

use crate::app::AppShell;
use crate::palette_state::{PaletteRow, PaletteSection};
use crate::theme::Theme;

/// The Ctrl+K overlay: the kit's own [`Command`] palette over our rows.
///
/// The kit brings the query box, the arrow-key selection, Enter, Escape, the scrolling
/// virtual list and the headings; we bring the rows (`palette_state.rs`) and the
/// filtering, which is why it is built with `filterable(false)`: the ranking is
/// `app_actions::fuzzy`'s, a pure function with its own tests, and the catalog half of
/// the list is answered by TIDAL rather than by matching the rows already on screen.
impl AppShell {
    pub(crate) fn render_palette(
        &mut self,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let palette = self.palette.as_ref()?;
        let state = palette.command.clone();
        let loading = palette.results.is_loading();
        let sections = self.palette_sections();
        let shell = cx.entity();
        let theme = *theme;

        let mut command = Command::new(&state)
            .filterable(false)
            .bordered(false)
            .max_h(theme.palette_list_height)
            .placeholder("Run a command, or search tracks, albums, artists and playlists…");
        for section in &sections {
            command = command.group(palette_group(section, &theme));
        }

        let on_query = shell.clone();
        let on_confirm = shell.clone();
        let on_cancel = shell.clone();
        let command = command
            .on_query(move |query, _window, cx| {
                let query = query.to_string();
                on_query.update(cx, |shell, cx| shell.palette_query_changed(query, cx));
            })
            .on_confirm(move |path, window, cx| {
                on_confirm.update(cx, |shell, cx| shell.run_palette_row(path, window, cx));
            })
            // The kit clears a non-empty query on the first Escape and propagates the
            // second one; this is that second one.
            .on_cancel(move |window, cx| {
                on_cancel.update(cx, |shell, cx| shell.close_palette(window, cx));
            });

        // The kit's own spinner in the query box, while TIDAL is answering the catalog
        // half of the list — set only on a change, since it notifies.
        if state.read(cx).is_loading() != loading {
            state.update(cx, |state, cx| state.set_loading(loading, window, cx));
        }

        Some(
            div()
                .id("palette-backdrop")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                // Clicking the page behind the palette closes it, the same as the
                // context menu's backdrop.
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|shell, _event, window, cx| shell.close_palette(window, cx)),
                )
                .child(
                    div()
                        .id("palette")
                        .mt(theme.palette_top_gap)
                        .w(theme.palette_width)
                        .rounded(theme.radius_lg)
                        // D-40: the kit's own `Command` paints a square-cornered fill of
                        // its own (the query box, the result list) that otherwise pokes
                        // out past this wrapper's rounded corners at all four corners.
                        .overflow_hidden()
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.border)
                        // The palette itself is not the backdrop: a click inside it
                        // (on a row, in the box) must not close it.
                        .on_mouse_down(MouseButton::Left, |_event, _window, cx| {
                            cx.stop_propagation();
                        })
                        .child(command),
                )
                .into_any_element(),
        )
    }

    /// Enter (or a click) on a row: run it, remember it, and close.
    ///
    /// `path` is the kit's `(section, row)` into the model we installed on this render,
    /// which is the same `palette_sections()` the rows were built from — rebuilt here
    /// rather than stored, so a stale click cannot run the wrong row: a row that is no
    /// longer there is no longer runnable.
    pub(crate) fn run_palette_row(
        &mut self,
        path: IndexPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sections = self.palette_sections();
        let Some(row) = sections
            .get(path.section)
            .and_then(|section| section.rows.get(path.row))
            .cloned()
        else {
            return;
        };
        self.close_palette(window, cx);
        match row {
            PaletteRow::Action(entry) => {
                if !entry.enabled {
                    return;
                }
                self.remember_palette_command(entry.invocation);
                self.run_action(entry.invocation, window, cx);
            }
            // A track found by search plays on its own, with `PlayContext::Search` —
            // exactly what clicking it on the search page does.
            PaletteRow::Track(track) => {
                self.play_track_now(vec![track], 0, app_core::PlayContext::Search, "Search", cx);
            }
            PaletteRow::Album(album) => {
                self.navigate(crate::nav::NavAction::OpenAlbum(album.id), cx)
            }
            PaletteRow::Artist(artist) => {
                self.navigate(crate::nav::NavAction::OpenArtist(artist.id), cx)
            }
            PaletteRow::Playlist(playlist) => {
                self.navigate(crate::nav::NavAction::OpenPlaylist(playlist.id), cx)
            }
        }
    }
}

/// One section as a kit group: the heading, then one item per row.
fn palette_group(section: &PaletteSection, theme: &Theme) -> CommandGroup {
    let mut group = CommandGroup::new().label(section.heading.clone());
    for row in &section.rows {
        group = group.item(palette_item(row, theme));
    }
    group
}

fn palette_item(row: &PaletteRow, theme: &Theme) -> CommandItem {
    match row {
        PaletteRow::Action(entry) => action_item(entry, theme),
        PaletteRow::Track(track) => {
            CommandItem::new().label(format!("{} — {}", track.title, track.artist_name))
        }
        PaletteRow::Album(album) => {
            CommandItem::new().label(format!("{} — {}", album.title, album.artist_name))
        }
        PaletteRow::Artist(artist) => CommandItem::new().label(artist.name.clone()),
        PaletteRow::Playlist(playlist) => CommandItem::new().label(playlist.name.clone()),
    }
}

/// An action row. One with a shortcut draws itself, so the hint can sit at the end of
/// the row; the rest are plain labels, which lets the kit keep their measured height
/// across a re-render (a row with a child of its own has to be laid out again).
fn action_item(entry: &ActionEntry, theme: &Theme) -> CommandItem {
    let item = CommandItem::new()
        .keywords(entry.keywords.iter().copied())
        .checked(entry.checked)
        .disabled(!entry.enabled);
    match entry.shortcut {
        None => item.label(entry.label.clone()),
        Some(shortcut) => {
            let label = SharedString::from(entry.label.clone());
            let theme = *theme;
            item.label(entry.label.clone())
                .child(move |_window, _cx| shortcut_row(label.clone(), shortcut, theme))
        }
    }
}

/// The label, then the shortcut as a small key cap at the end of the row.
fn shortcut_row(label: SharedString, shortcut: Shortcut, theme: Theme) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(theme.gap)
        .w_full()
        .child(div().flex_1().child(label))
        .child(
            div()
                .flex_none()
                .px(theme.gap_small)
                .rounded(theme.radius_small)
                .bg(theme.surface_active)
                .text_color(theme.text_muted)
                .child(shortcut.label()),
        )
}
