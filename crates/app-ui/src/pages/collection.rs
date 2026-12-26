use app_catalog::{TrackListId, TrackListKind};
use app_core::{Album, Artist, PlayContext, Playlist, Track};
use gpui::component::scroll::ScrollableElement;
use gpui::{AnyElement, Context, IntoElement, SharedString, Styled, Window, div, prelude::*, px};

use crate::app::AppShell;
use crate::components::status::{empty_line, loading_line, retry_block};
use crate::components::track_list;
use crate::favorite_action::tolerate;
use crate::favorite_message::favorite_load_failure_toast;
use crate::loadable::{Loadable, run_through_background};
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

/// The signed-in user's favorites across every kind, loaded together so the page has
/// one `Loadable` (the active tab picks which part of it to render).
#[derive(Debug, Clone)]
pub(crate) struct CollectionData {
    pub(crate) favorite_tracks: Vec<Track>,
    pub(crate) favorite_albums: Vec<Album>,
    pub(crate) favorite_artists: Vec<Artist>,
    pub(crate) playlists: Vec<Playlist>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum CollectionTab {
    #[default]
    Tracks,
    Albums,
    Artists,
    Playlists,
}

impl CollectionTab {
    const ALL: [CollectionTab; 4] = [
        CollectionTab::Tracks,
        CollectionTab::Albums,
        CollectionTab::Artists,
        CollectionTab::Playlists,
    ];

    fn label(self) -> &'static str {
        match self {
            CollectionTab::Tracks => "Tracks",
            CollectionTab::Albums => "Albums",
            CollectionTab::Artists => "Artists",
            CollectionTab::Playlists => "Playlists",
        }
    }
}

impl AppShell {
    pub(crate) fn render_collection(
        &mut self,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        if matches!(self.collection, Loadable::NotRequested) {
            self.load_collection(cx);
        }

        let header = self.collection_header(theme, cx);
        let body: AnyElement = match self.collection.clone() {
            Loadable::NotRequested | Loadable::Loading => loading_line(theme).into_any_element(),
            Loadable::Failed { message } => retry_block(
                theme,
                &message,
                "retry-collection",
                cx.listener(|this, _, _, cx| {
                    this.collection = Loadable::NotRequested;
                    cx.notify();
                }),
            )
            .into_any_element(),
            Loadable::Ready(data)
                if data.favorite_tracks.is_empty()
                    && data.favorite_albums.is_empty()
                    && data.favorite_artists.is_empty()
                    && data.playlists.is_empty() =>
            {
                empty_line(theme, "No favorites yet.").into_any_element()
            }
            Loadable::Ready(data) => self.collection_tab_view(theme, data, window, cx),
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h(px(0.0))
            .p(theme.page_padding)
            .gap(theme.gap)
            .child(header)
            .child(div().flex_1().min_h(px(0.0)).child(body))
    }

    /// A title to match every other page (D37 — this was the one page in the sidebar
    /// without one), the tabs next to it, and the sort pill right-aligned rather than
    /// sitting right after "Playlists" where it read as a fifth, grey-filled tab.
    fn collection_header(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let active = self.collection_tab;
        let mut tabs = Vec::new();
        for tab in CollectionTab::ALL {
            let is_active = tab == active;
            tabs.push(self.segmented_tab(
                theme,
                tab.label(),
                tab.label(),
                is_active,
                cx,
                move |this, cx| {
                    this.collection_tab = tab;
                    cx.notify();
                },
            ));
        }
        // The sort control belongs to the track list, so it is only offered on that tab;
        // sorting album/artist/playlist cards is not part of this item.
        let sort = if active == CollectionTab::Tracks {
            Some(self.sort_button(theme, TrackListKind::Favorites, favorites_list(), cx))
        } else {
            None
        };
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(theme.gap)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme.gap_small)
                    .child(
                        div()
                            .text_color(theme.text)
                            .type_title1()
                            .child("My Collection"),
                    )
                    .children(tabs),
            )
            .children(sort)
    }

    fn collection_tab_view(
        &mut self,
        theme: &Theme,
        data: CollectionData,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match self.collection_tab {
            CollectionTab::Tracks if data.favorite_tracks.is_empty() => {
                empty_line(theme, "No favorite tracks yet.").into_any_element()
            }
            CollectionTab::Tracks => {
                // Sorted the way this list was last left (one remembered choice for the
                // whole collection), and the row handlers are handed the sorted vector
                // so playing a row queues what that row shows.
                let tracks = self.sorted_rows(&favorites_list(), data.favorite_tracks);
                tracing::debug!(target: "app_ui::render", page = "collection-tracks", rows = tracks.len());
                let current_track_id = self
                    .services
                    .player
                    .state()
                    .current_track()
                    .map(|t| t.id.clone());
                let theme = *theme;
                let sizes = track_list::item_heights(tracks.len(), theme.row_height, None);
                track_list::virtual_list(
                    SharedString::from("collection-tracks"),
                    sizes,
                    theme.gap_small,
                    window,
                    cx,
                    move |this, index, _window, cx| {
                        this.track_row(
                            &theme,
                            &tracks[index],
                            tracks.clone(),
                            index,
                            PlayContext::Favorites,
                            "Favorites".to_string(),
                            current_track_id.as_ref(),
                            cx,
                        )
                        .into_any_element()
                    },
                )
            }
            CollectionTab::Albums if data.favorite_albums.is_empty() => {
                empty_line(theme, "No favorite albums yet.").into_any_element()
            }
            CollectionTab::Albums => {
                let mut album_cards = Vec::new();
                for album in data.favorite_albums {
                    album_cards.push(self.album_card(theme, album, cx));
                }
                div()
                    .size_full()
                    .overflow_y_scrollbar()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(theme.gap)
                            .children(album_cards),
                    )
                    .into_any_element()
            }
            CollectionTab::Artists if data.favorite_artists.is_empty() => {
                empty_line(theme, "No favorite artists yet.").into_any_element()
            }
            CollectionTab::Artists => {
                let mut artist_cards = Vec::new();
                for artist in data.favorite_artists {
                    artist_cards.push(self.artist_card(theme, artist, cx));
                }
                div()
                    .size_full()
                    .overflow_y_scrollbar()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(theme.gap)
                            .children(artist_cards),
                    )
                    .into_any_element()
            }
            CollectionTab::Playlists if data.playlists.is_empty() => {
                empty_line(theme, "No playlists yet.").into_any_element()
            }
            CollectionTab::Playlists => {
                let mut playlist_cards = Vec::new();
                for playlist in data.playlists {
                    playlist_cards.push(self.playlist_card(theme, playlist, cx));
                }
                div()
                    .size_full()
                    .overflow_y_scrollbar()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(theme.gap)
                            .children(playlist_cards),
                    )
                    .into_any_element()
            }
        }
    }

    /// Asks for every favorite list again. Unlike the plain `NotRequested` gate this
    /// used to sit behind, this now also runs on re-entering the page and on a favorite
    /// change elsewhere (D4) — both of which can find the page already `Ready`, so a
    /// reload over a one that already loaded keeps showing the old rows rather than
    /// blanking the page for the length of a round trip.
    pub(crate) fn load_collection(&mut self, cx: &mut Context<Self>) {
        self.collection_generation += 1;
        let generation = self.collection_generation;
        if !matches!(self.collection, Loadable::Ready(_)) {
            self.collection = Loadable::Loading;
        }
        let library = self.services.library.clone();
        let runtime = self.services.background.clone();
        // Tracks are the one list this page cannot do without (an empty page is
        // more honest than a page that silently hid every tab); albums, artists
        // and playlists are best effort, same split as `favorite_action::tolerate`
        // uses for the heart cache — one of those three being refused must not
        // blank the other tabs that did load.
        cx.spawn(async move |this, cx| {
            let result = run_through_background(runtime, async move {
                let favorite_tracks = library.favorite_tracks().await?;
                let mut skipped = Vec::new();
                let favorite_albums =
                    tolerate("albums", library.favorite_albums().await, &mut skipped);
                let favorite_artists =
                    tolerate("artists", library.favorite_artists().await, &mut skipped);
                let playlists = tolerate("playlists", library.playlists().await, &mut skipped);
                Ok((
                    CollectionData {
                        favorite_tracks,
                        favorite_albums,
                        favorite_artists,
                        playlists,
                    },
                    skipped,
                ))
            })
            .await;
            let _ = this.update(cx, |shell, cx| {
                if shell.collection_generation != generation {
                    return;
                }
                if let Ok((_, skipped)) = &result
                    && let Some(first) = skipped.first()
                {
                    shell.show_error_toast(favorite_load_failure_toast(first), cx);
                }
                shell.collection = Loadable::from_result(result.map(|(data, _)| data));
                cx.notify();
            });
        })
        .detach();
    }
}

/// There is only one favorite-tracks list, so its remembered sort has one key.
fn favorites_list() -> TrackListId {
    TrackListKind::Favorites.list_id("")
}
