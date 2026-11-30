use std::future::Future;
use std::time::Duration;

use app_core::{AlbumId, ArtistId, CoreError, PlaylistId, TrackId, error_chain};
use gpui::Context;

use crate::app::AppShell;
use crate::components::favorites::FavoriteIds;
use crate::favorite_message::{
    FavoriteKind, favorite_failure_toast, favorite_load_failure_toast, short_reason,
};
use crate::loadable::{Loadable, run_through_background};

/// How long to wait before the second and the third try at loading the favorite id set.
/// Its length plus one is how many tries a failing load gets before the shell gives up
/// and says so; opening the Collection page asks again (`retry_failed_favorites`).
const RETRY_DELAYS: [Duration; 2] = [Duration::from_millis(400), Duration::from_millis(1_200)];

/// How long to wait after `attempt` failed, or `None` when that was the last try.
fn retry_delay(attempt: u32) -> Option<Duration> {
    RETRY_DELAYS
        .get(attempt.saturating_sub(1) as usize)
        .copied()
}

impl AppShell {
    /// Loads every favorite id once per session. Called from the top of `Render::render`
    /// (favorites are needed across nearly every page, unlike e.g. Home's data, which
    /// only that one page needs) so there is one trigger site, not one per page.
    pub(crate) fn ensure_favorites_loaded(&mut self, cx: &mut Context<Self>) {
        if matches!(self.favorite_ids, Loadable::NotRequested) {
            self.load_favorite_ids(1, cx);
        }
    }

    /// Asks TIDAL for the id set again after a load that ran out of tries — what opening
    /// the Collection page (the one page that is nothing but favorites) does, so a user
    /// whose first load failed is never stuck with empty hearts for the whole session.
    pub(crate) fn retry_failed_favorites(&mut self, cx: &mut Context<Self>) {
        if matches!(self.favorite_ids, Loadable::Failed { .. }) {
            self.load_favorite_ids(1, cx);
        }
    }

    /// `attempt` counts from 1 and only grows through `retry_delay`'s backoff.
    fn load_favorite_ids(&mut self, attempt: u32, cx: &mut Context<Self>) {
        // A reload over a set that already loaded keeps showing the old one: blanking
        // every heart in the window for the length of a round trip would look like a bug.
        if !matches!(self.favorite_ids, Loadable::Ready(_)) {
            self.favorite_ids = Loadable::Loading;
        }
        let library = self.services.library.clone();
        let runtime = self.services.background.clone();
        cx.spawn(async move |this, cx| {
            let result = run_through_background(runtime, async move {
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
            })
            .await;
            let _ = this.update(cx, |shell, cx| {
                match result {
                    Ok(ids) => {
                        shell.favorite_ids = Loadable::Ready(ids);
                        shell.pending_favorites.clear_all();
                    }
                    Err(err) => shell.favorite_load_failed(&err, attempt, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Logs the whole failure, schedules the next try, and tells the user once the tries
    /// have run out — one toast per failed load, not one per attempt.
    fn favorite_load_failed(&mut self, err: &CoreError, attempt: u32, cx: &mut Context<Self>) {
        tracing::warn!(
            target: "favorites",
            attempt,
            error = %error_chain(err),
            "loading the favorite ids failed"
        );
        let reason = short_reason(&err.to_string());
        self.favorite_ids = Loadable::Failed {
            message: reason.clone(),
        };
        match retry_delay(attempt) {
            Some(delay) => {
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(delay).await;
                    let _ = this.update(cx, |shell, cx| shell.load_favorite_ids(attempt + 1, cx));
                })
                .detach();
            }
            None => self.show_error_toast(favorite_load_failure_toast(&reason), cx),
        }
    }

    pub(crate) fn toggle_favorite_track(
        &mut self,
        id: TrackId,
        title: &str,
        cx: &mut Context<Self>,
    ) {
        let adding = !self.is_favorite_track(&id);
        let library = self.services.library.clone();
        let call_id = id.clone();
        self.toggle_favorite(
            FavoriteKind::Track,
            id.as_str().to_string(),
            title.to_string(),
            adding,
            async move {
                if adding {
                    library.add_favorite_track(call_id).await
                } else {
                    library.remove_favorite_track(call_id).await
                }
            },
            cx,
        );
    }

    pub(crate) fn toggle_favorite_album(
        &mut self,
        id: AlbumId,
        title: &str,
        cx: &mut Context<Self>,
    ) {
        let adding = !self.is_favorite_album(&id);
        let library = self.services.library.clone();
        let call_id = id.clone();
        self.toggle_favorite(
            FavoriteKind::Album,
            id.as_str().to_string(),
            title.to_string(),
            adding,
            async move {
                if adding {
                    library.add_favorite_album(call_id).await
                } else {
                    library.remove_favorite_album(call_id).await
                }
            },
            cx,
        );
    }

    pub(crate) fn toggle_favorite_artist(
        &mut self,
        id: ArtistId,
        name: &str,
        cx: &mut Context<Self>,
    ) {
        let adding = !self.is_favorite_artist(&id);
        let library = self.services.library.clone();
        let call_id = id.clone();
        self.toggle_favorite(
            FavoriteKind::Artist,
            id.as_str().to_string(),
            name.to_string(),
            adding,
            async move {
                if adding {
                    library.add_favorite_artist(call_id).await
                } else {
                    library.remove_favorite_artist(call_id).await
                }
            },
            cx,
        );
    }

    pub(crate) fn toggle_favorite_playlist(
        &mut self,
        id: PlaylistId,
        name: &str,
        cx: &mut Context<Self>,
    ) {
        let adding = !self.is_favorite_playlist(&id);
        let library = self.services.library.clone();
        let call_id = id.clone();
        self.toggle_favorite(
            FavoriteKind::Playlist,
            id.as_str().to_string(),
            name.to_string(),
            adding,
            async move {
                if adding {
                    library.add_favorite_playlist(call_id).await
                } else {
                    library.remove_favorite_playlist(call_id).await
                }
            },
            cx,
        );
    }

    /// The one path every heart goes through: record what the user asked for (so the
    /// heart flips at once, `Ready` cache or not), make the call off the UI thread, then
    /// either make the cache agree or roll the intent back with a visible, logged reason.
    fn toggle_favorite<Fut>(
        &mut self,
        kind: FavoriteKind,
        id: String,
        title: String,
        adding: bool,
        call: Fut,
        cx: &mut Context<Self>,
    ) where
        Fut: Future<Output = Result<(), CoreError>> + Send + 'static,
    {
        self.pending_favorites.set(kind, &id, adding);
        cx.notify();

        let runtime = self.services.background.clone();
        cx.spawn(async move |this, cx| {
            let result = run_through_background(runtime, call).await;
            let _ = this.update(cx, |shell, cx| {
                match result {
                    Ok(()) => shell.favorite_toggled(kind, &id, adding, cx),
                    Err(err) => {
                        tracing::warn!(
                            target: "favorites",
                            kind = ?kind,
                            adding,
                            error = %error_chain(&err),
                            "tidal refused a favorite change"
                        );
                        // Dropping the intent is the rollback: the heart goes back to
                        // whatever the loaded set says (or to nothing, if it never loaded).
                        shell.pending_favorites.clear(kind, &id);
                        shell.show_error_toast(
                            favorite_failure_toast(kind, adding, &title, &err.to_string()),
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// TIDAL took the change. If the cache can hold it, hold it there; if it cannot
    /// (never loaded, still loading, failed), ask for the whole set again so the heart
    /// still ends up telling the truth — the intent stays until that lands.
    fn favorite_toggled(
        &mut self,
        kind: FavoriteKind,
        id: &str,
        adding: bool,
        cx: &mut Context<Self>,
    ) {
        if let Loadable::Ready(ids) = &mut self.favorite_ids {
            ids.apply(kind, id, adding);
            self.pending_favorites.clear(kind, id);
        } else {
            self.load_favorite_ids(1, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_two_failures_are_retried_and_the_third_is_not() {
        assert_eq!(retry_delay(1), Some(Duration::from_millis(400)));
        assert_eq!(retry_delay(2), Some(Duration::from_millis(1_200)));
        assert_eq!(retry_delay(3), None);
    }

    #[test]
    fn the_retry_table_is_three_tries_in_total() {
        assert_eq!(RETRY_DELAYS.len() + 1, 3);
    }
}
