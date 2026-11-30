use std::collections::HashSet;

use app_core::{AlbumId, ArtistId, PlaylistId, TrackId};
use gpui::{Context, IntoElement, SharedString, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::components::badges::heart_icon;
use crate::favorite_message::FavoriteKind;
use crate::loadable::Loadable;
use crate::theme::Theme;

/// The signed-in user's favorite ids across every kind, loaded once per session (see
/// `AppShell::ensure_favorites_loaded` in `favorite_action.rs`) so a heart on any page can
/// answer "is this favorited?" from memory instead of a round trip. A toggle in flight is
/// not in here but in `PendingFavorites`, which every `is_favorite_*` reads first.
#[derive(Debug, Clone, Default)]
pub(crate) struct FavoriteIds {
    pub(crate) tracks: HashSet<TrackId>,
    pub(crate) albums: HashSet<AlbumId>,
    pub(crate) artists: HashSet<ArtistId>,
    pub(crate) playlists: HashSet<PlaylistId>,
}

impl FavoriteIds {
    /// Records a change TIDAL has confirmed. Takes the id as text because the one caller
    /// (`AppShell::favorite_toggled`) is generic over the four kinds.
    pub(crate) fn apply(&mut self, kind: FavoriteKind, id: &str, favorite: bool) {
        match kind {
            FavoriteKind::Track => edit(&mut self.tracks, TrackId::new(id), favorite),
            FavoriteKind::Album => edit(&mut self.albums, AlbumId::new(id), favorite),
            FavoriteKind::Artist => edit(&mut self.artists, ArtistId::new(id), favorite),
            FavoriteKind::Playlist => edit(&mut self.playlists, PlaylistId::new(id), favorite),
        }
    }
}

fn edit<Id: std::hash::Hash + Eq>(ids: &mut HashSet<Id>, id: Id, favorite: bool) {
    if favorite {
        ids.insert(id);
    } else {
        ids.remove(&id);
    }
}

impl AppShell {
    pub(crate) fn is_favorite_track(&self, id: &TrackId) -> bool {
        self.pending_favorites
            .state(FavoriteKind::Track, id.as_str())
            .unwrap_or_else(
                || matches!(&self.favorite_ids, Loadable::Ready(ids) if ids.tracks.contains(id)),
            )
    }

    pub(crate) fn is_favorite_album(&self, id: &AlbumId) -> bool {
        self.pending_favorites
            .state(FavoriteKind::Album, id.as_str())
            .unwrap_or_else(
                || matches!(&self.favorite_ids, Loadable::Ready(ids) if ids.albums.contains(id)),
            )
    }

    pub(crate) fn is_favorite_artist(&self, id: &ArtistId) -> bool {
        self.pending_favorites
            .state(FavoriteKind::Artist, id.as_str())
            .unwrap_or_else(
                || matches!(&self.favorite_ids, Loadable::Ready(ids) if ids.artists.contains(id)),
            )
    }

    pub(crate) fn is_favorite_playlist(&self, id: &PlaylistId) -> bool {
        self.pending_favorites
            .state(FavoriteKind::Playlist, id.as_str())
            .unwrap_or_else(
                || matches!(&self.favorite_ids, Loadable::Ready(ids) if ids.playlists.contains(id)),
            )
    }

    /// `key` disambiguates this button's element id from another heart for the same
    /// track elsewhere in the same list — the queue can hold one track twice. `title` is
    /// only used to name the track in a failure toast.
    pub(crate) fn favorite_track_button(
        &mut self,
        theme: &Theme,
        id: &TrackId,
        title: &str,
        key: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let filled = self.is_favorite_track(id);
        let target = id.clone();
        let title = title.to_string();
        div()
            .id(SharedString::from(format!("fav-track-{key}")))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _event, _window, cx| {
                cx.stop_propagation();
                this.toggle_favorite_track(target.clone(), &title, cx);
            }))
            .child(heart_icon(theme, filled))
    }

    pub(crate) fn favorite_album_button(
        &mut self,
        theme: &Theme,
        id: &AlbumId,
        title: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let filled = self.is_favorite_album(id);
        let target = id.clone();
        let title = title.to_string();
        div()
            .id(SharedString::from(format!("fav-album-{id}")))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _event, _window, cx| {
                cx.stop_propagation();
                this.toggle_favorite_album(target.clone(), &title, cx);
            }))
            .child(heart_icon(theme, filled))
    }

    pub(crate) fn favorite_artist_button(
        &mut self,
        theme: &Theme,
        id: &ArtistId,
        name: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let filled = self.is_favorite_artist(id);
        let target = id.clone();
        let name = name.to_string();
        div()
            .id(SharedString::from(format!("fav-artist-{id}")))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _event, _window, cx| {
                cx.stop_propagation();
                this.toggle_favorite_artist(target.clone(), &name, cx);
            }))
            .child(heart_icon(theme, filled))
    }

    pub(crate) fn favorite_playlist_button(
        &mut self,
        theme: &Theme,
        id: &PlaylistId,
        name: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let filled = self.is_favorite_playlist(id);
        let target = id.clone();
        let name = name.to_string();
        div()
            .id(SharedString::from(format!("fav-playlist-{id}")))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _event, _window, cx| {
                cx.stop_propagation();
                this.toggle_favorite_playlist(target.clone(), &name, cx);
            }))
            .child(heart_icon(theme, filled))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applying_a_confirmed_change_edits_the_right_set() {
        let mut ids = FavoriteIds::default();
        ids.apply(FavoriteKind::Track, "t1", true);
        assert!(ids.tracks.contains(&TrackId::new("t1")));
        assert!(ids.albums.is_empty());

        ids.apply(FavoriteKind::Track, "t1", false);
        assert!(ids.tracks.is_empty());
    }

    #[test]
    fn applying_the_same_id_twice_adds_it_once() {
        let mut ids = FavoriteIds::default();
        ids.apply(FavoriteKind::Album, "a1", true);
        ids.apply(FavoriteKind::Album, "a1", true);
        assert_eq!(ids.albums.len(), 1);
    }

    #[test]
    fn removing_an_id_that_is_not_there_is_harmless() {
        let mut ids = FavoriteIds::default();
        ids.apply(FavoriteKind::Playlist, "p1", false);
        assert!(ids.playlists.is_empty());
    }
}
