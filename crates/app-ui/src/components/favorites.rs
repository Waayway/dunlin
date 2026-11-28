use std::collections::HashSet;

use app_core::{AlbumId, ArtistId, PlaylistId, TrackId};
use gpui::{Context, IntoElement, SharedString, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::components::badges::heart_icon;
use crate::loadable::{Loadable, run_through_background};
use crate::theme::Theme;

/// The signed-in user's favorite ids across every kind, loaded once per session (see
/// `AppShell::ensure_favorites_loaded`) so a heart on any page can answer "is this
/// favorited?" from memory instead of a round trip, and toggling it updates this same
/// cache optimistically.
#[derive(Debug, Clone, Default)]
pub(crate) struct FavoriteIds {
    pub(crate) tracks: HashSet<TrackId>,
    pub(crate) albums: HashSet<AlbumId>,
    pub(crate) artists: HashSet<ArtistId>,
    pub(crate) playlists: HashSet<PlaylistId>,
}

impl AppShell {
    /// Loads every favorite id once per session. Called from the top of `Render::render`
    /// (favorites are needed across nearly every page, unlike e.g. Home's data, which
    /// only that one page needs) so there is one trigger site, not one per page.
    pub(crate) fn ensure_favorites_loaded(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.favorite_ids, Loadable::NotRequested) {
            return;
        }
        self.favorite_ids = Loadable::Loading;
        let library = self.services.library.clone();
        self.load(
            cx,
            async move {
                let tracks = library
                    .favorite_tracks()
                    .await?
                    .into_iter()
                    .map(|t| t.id)
                    .collect();
                let albums = library
                    .favorite_albums()
                    .await?
                    .into_iter()
                    .map(|a| a.id)
                    .collect();
                let artists = library
                    .favorite_artists()
                    .await?
                    .into_iter()
                    .map(|a| a.id)
                    .collect();
                let playlists = library
                    .playlists()
                    .await?
                    .into_iter()
                    .map(|p| p.id)
                    .collect();
                Ok(FavoriteIds {
                    tracks,
                    albums,
                    artists,
                    playlists,
                })
            },
            |shell, loaded| shell.favorite_ids = loaded,
        );
    }

    pub(crate) fn is_favorite_track(&self, id: &TrackId) -> bool {
        matches!(&self.favorite_ids, Loadable::Ready(ids) if ids.tracks.contains(id))
    }

    pub(crate) fn is_favorite_album(&self, id: &AlbumId) -> bool {
        matches!(&self.favorite_ids, Loadable::Ready(ids) if ids.albums.contains(id))
    }

    pub(crate) fn is_favorite_artist(&self, id: &ArtistId) -> bool {
        matches!(&self.favorite_ids, Loadable::Ready(ids) if ids.artists.contains(id))
    }

    pub(crate) fn is_favorite_playlist(&self, id: &PlaylistId) -> bool {
        matches!(&self.favorite_ids, Loadable::Ready(ids) if ids.playlists.contains(id))
    }

    /// Toggles a track's favorite state: the cache (and so every heart showing this
    /// id) updates immediately; a failed call rolls the cache back and leaves
    /// `favorite_error` set for a visible error line.
    pub(crate) fn toggle_favorite_track(&mut self, id: TrackId, cx: &mut Context<Self>) {
        self.favorite_error = None;
        let now_favorite = !self.is_favorite_track(&id);
        if let Loadable::Ready(ids) = &mut self.favorite_ids {
            if now_favorite {
                ids.tracks.insert(id.clone());
            } else {
                ids.tracks.remove(&id);
            }
        }
        cx.notify();

        let library = self.services.library.clone();
        let runtime = self.services.background.clone();
        let call_id = id.clone();
        cx.spawn(async move |this, cx| {
            let result = run_through_background(runtime, async move {
                if now_favorite {
                    library.add_favorite_track(call_id).await
                } else {
                    library.remove_favorite_track(call_id).await
                }
            })
            .await;
            let _ = this.update(cx, |shell, cx| {
                if let Err(err) = result {
                    if let Loadable::Ready(ids) = &mut shell.favorite_ids {
                        if now_favorite {
                            ids.tracks.remove(&id);
                        } else {
                            ids.tracks.insert(id.clone());
                        }
                    }
                    shell.favorite_error = Some(err.to_string());
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn toggle_favorite_album(&mut self, id: AlbumId, cx: &mut Context<Self>) {
        self.favorite_error = None;
        let now_favorite = !self.is_favorite_album(&id);
        if let Loadable::Ready(ids) = &mut self.favorite_ids {
            if now_favorite {
                ids.albums.insert(id.clone());
            } else {
                ids.albums.remove(&id);
            }
        }
        cx.notify();

        let library = self.services.library.clone();
        let runtime = self.services.background.clone();
        let call_id = id.clone();
        cx.spawn(async move |this, cx| {
            let result = run_through_background(runtime, async move {
                if now_favorite {
                    library.add_favorite_album(call_id).await
                } else {
                    library.remove_favorite_album(call_id).await
                }
            })
            .await;
            let _ = this.update(cx, |shell, cx| {
                if let Err(err) = result {
                    if let Loadable::Ready(ids) = &mut shell.favorite_ids {
                        if now_favorite {
                            ids.albums.remove(&id);
                        } else {
                            ids.albums.insert(id.clone());
                        }
                    }
                    shell.favorite_error = Some(err.to_string());
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn toggle_favorite_artist(&mut self, id: ArtistId, cx: &mut Context<Self>) {
        self.favorite_error = None;
        let now_favorite = !self.is_favorite_artist(&id);
        if let Loadable::Ready(ids) = &mut self.favorite_ids {
            if now_favorite {
                ids.artists.insert(id.clone());
            } else {
                ids.artists.remove(&id);
            }
        }
        cx.notify();

        let library = self.services.library.clone();
        let runtime = self.services.background.clone();
        let call_id = id.clone();
        cx.spawn(async move |this, cx| {
            let result = run_through_background(runtime, async move {
                if now_favorite {
                    library.add_favorite_artist(call_id).await
                } else {
                    library.remove_favorite_artist(call_id).await
                }
            })
            .await;
            let _ = this.update(cx, |shell, cx| {
                if let Err(err) = result {
                    if let Loadable::Ready(ids) = &mut shell.favorite_ids {
                        if now_favorite {
                            ids.artists.remove(&id);
                        } else {
                            ids.artists.insert(id.clone());
                        }
                    }
                    shell.favorite_error = Some(err.to_string());
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn toggle_favorite_playlist(&mut self, id: PlaylistId, cx: &mut Context<Self>) {
        self.favorite_error = None;
        let now_favorite = !self.is_favorite_playlist(&id);
        if let Loadable::Ready(ids) = &mut self.favorite_ids {
            if now_favorite {
                ids.playlists.insert(id.clone());
            } else {
                ids.playlists.remove(&id);
            }
        }
        cx.notify();

        let library = self.services.library.clone();
        let runtime = self.services.background.clone();
        let call_id = id.clone();
        cx.spawn(async move |this, cx| {
            let result = run_through_background(runtime, async move {
                if now_favorite {
                    library.add_favorite_playlist(call_id).await
                } else {
                    library.remove_favorite_playlist(call_id).await
                }
            })
            .await;
            let _ = this.update(cx, |shell, cx| {
                if let Err(err) = result {
                    if let Loadable::Ready(ids) = &mut shell.favorite_ids {
                        if now_favorite {
                            ids.playlists.remove(&id);
                        } else {
                            ids.playlists.insert(id.clone());
                        }
                    }
                    shell.favorite_error = Some(err.to_string());
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// `key` disambiguates this button's element id from another heart for the same
    /// track elsewhere in the same list — the queue can hold one track twice.
    pub(crate) fn favorite_track_button(
        &mut self,
        theme: &Theme,
        id: &TrackId,
        key: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let filled = self.is_favorite_track(id);
        let target = id.clone();
        div()
            .id(SharedString::from(format!("fav-track-{key}")))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _event, _window, cx| {
                cx.stop_propagation();
                this.toggle_favorite_track(target.clone(), cx);
            }))
            .child(heart_icon(theme, filled))
    }

    pub(crate) fn favorite_album_button(
        &mut self,
        theme: &Theme,
        id: &AlbumId,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let filled = self.is_favorite_album(id);
        let target = id.clone();
        div()
            .id(SharedString::from(format!("fav-album-{id}")))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _event, _window, cx| {
                cx.stop_propagation();
                this.toggle_favorite_album(target.clone(), cx);
            }))
            .child(heart_icon(theme, filled))
    }

    pub(crate) fn favorite_artist_button(
        &mut self,
        theme: &Theme,
        id: &ArtistId,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let filled = self.is_favorite_artist(id);
        let target = id.clone();
        div()
            .id(SharedString::from(format!("fav-artist-{id}")))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _event, _window, cx| {
                cx.stop_propagation();
                this.toggle_favorite_artist(target.clone(), cx);
            }))
            .child(heart_icon(theme, filled))
    }

    pub(crate) fn favorite_playlist_button(
        &mut self,
        theme: &Theme,
        id: &PlaylistId,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let filled = self.is_favorite_playlist(id);
        let target = id.clone();
        div()
            .id(SharedString::from(format!("fav-playlist-{id}")))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _event, _window, cx| {
                cx.stop_propagation();
                this.toggle_favorite_playlist(target.clone(), cx);
            }))
            .child(heart_icon(theme, filled))
    }
}
