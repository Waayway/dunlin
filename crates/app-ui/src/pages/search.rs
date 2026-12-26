use app_core::PlayContext;
use gpui::component::input::Input;
use gpui::{AnyElement, Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::components::status::{empty_line, loading_line, retry_block, searching_line};
use crate::loadable::Loadable;
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

/// Tracks past this count are hidden behind "Show all" (D14) — artists and albums are
/// cards that wrap, so only the one-row-per-item tracks list needs a cap at all.
const TRACK_CAP: usize = 8;

impl AppShell {
    pub(crate) fn render_search(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        // The kit's `Input`/`InputState`: it owns the caret, the selection and the
        // clipboard, and `ShellInputs` already wired its `Change` to the debounced
        // search.
        let input = Input::new(&self.inputs.search);
        let loading = self.search_loading;
        // D15: shown above whatever `search_results` still has, rather than that
        // field itself ever becoming `Loading` again mid-session — see
        // `AppShell::trigger_search`'s doc for why the two are kept apart.
        let banner = loading.then(|| searching_line(theme));

        let body: AnyElement = match self.search_results.clone() {
            Loadable::NotRequested if loading => div().into_any_element(),
            Loadable::NotRequested => {
                empty_line(theme, "Type to search tracks, albums and artists.").into_any_element()
            }
            Loadable::Loading => loading_line(theme).into_any_element(),
            Loadable::Failed { message } => retry_block(
                theme,
                &message,
                "retry-search",
                cx.listener(|this, _, _, cx| this.trigger_search(cx)),
            )
            .into_any_element(),
            Loadable::Ready(results)
                if results.tracks.is_empty()
                    && results.albums.is_empty()
                    && results.artists.is_empty() =>
            {
                if loading {
                    div().into_any_element()
                } else {
                    empty_line(theme, "No results.").into_any_element()
                }
            }
            Loadable::Ready(results) => {
                let mut sections = Vec::new();

                if !results.artists.is_empty() {
                    let mut artist_cards = Vec::new();
                    for artist in results.artists {
                        artist_cards.push(self.artist_card(theme, artist, cx));
                    }
                    sections.push(search_section(
                        theme,
                        "Artists",
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(theme.gap)
                            .children(artist_cards)
                            .into_any_element(),
                    ));
                }

                if !results.albums.is_empty() {
                    let mut album_cards = Vec::new();
                    for album in results.albums {
                        album_cards.push(self.album_card(theme, album, cx));
                    }
                    sections.push(search_section(
                        theme,
                        "Albums",
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(theme.gap)
                            .children(album_cards)
                            .into_any_element(),
                    ));
                }

                if !results.tracks.is_empty() {
                    let expanded = self.search_tracks_expanded;
                    let capped = !expanded && results.tracks.len() > TRACK_CAP;
                    let shown = if capped {
                        &results.tracks[..TRACK_CAP]
                    } else {
                        &results.tracks[..]
                    };
                    let current_track_id = self
                        .services
                        .player
                        .state()
                        .current_track()
                        .map(|t| t.id.clone());
                    let mut track_rows = Vec::new();
                    for (index, track) in shown.iter().enumerate() {
                        track_rows.push(self.track_row(
                            theme,
                            track,
                            results.tracks.clone(),
                            index,
                            PlayContext::Search,
                            "Search results".to_string(),
                            current_track_id.as_ref(),
                            cx,
                        ));
                    }
                    let mut column = div()
                        .flex()
                        .flex_col()
                        .gap(theme.gap_small)
                        .children(track_rows);
                    if capped {
                        column = column.child(self.search_show_all_tracks_button(theme, cx));
                    }
                    sections.push(search_section(theme, "Tracks", column.into_any_element()));
                }

                div()
                    .flex()
                    .flex_col()
                    .gap(theme.gap)
                    .children(sections)
                    .into_any_element()
            }
        };

        div()
            .flex()
            .flex_col()
            .gap(theme.gap)
            .p(theme.page_padding)
            .child(input)
            .children(banner)
            .child(body)
    }

    fn search_show_all_tracks_button(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id("search-show-all-tracks")
            .cursor_pointer()
            .text_color(theme.text_muted)
            .hover(|row| row.text_color(theme.text))
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.search_tracks_expanded = true;
                cx.notify();
            }))
            .child("Show all")
    }
}

/// A results section with its own heading (`type_title2`, the same the artist page's
/// "Top Tracks"/"Albums" headings use) — D14: search used to show an unlabelled album
/// card, then unlabelled artist cards, under every track.
fn search_section(theme: &Theme, heading: &'static str, body: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme.gap_small)
        .child(div().text_color(theme.text).type_title2().child(heading))
        .child(body)
        .into_any_element()
}
