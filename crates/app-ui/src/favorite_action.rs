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

/// One of the best-effort favourite lists: its items, or nothing plus a logged, user-readable
/// note (`"artists: <reason>"`) in `skipped` when TIDAL refused it.
pub(crate) fn tolerate<T>(
    what: &str,
    result: Result<Vec<T>, CoreError>,
    skipped: &mut Vec<String>,
) -> Vec<T> {
    match result {
        Ok(items) => items,
        Err(err) => {
            tracing::warn!(
                target: "app_ui::favorites",
                list = what,
                error = %error_chain(&err),
                "a favorite list failed to load; the others still count"
            );
            skipped.push(format!("{what}: {}", short_reason(&err.to_string())));
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tolerate_tests {
    use super::*;

    #[test]
    fn a_refused_list_is_empty_and_noted_not_fatal() {
        let mut skipped = Vec::new();
        let items = tolerate::<u32>(
            "artists",
            Err(CoreError::Other("HTTP 400 Bad Request".to_string())),
            &mut skipped,
        );
        assert!(items.is_empty());
        assert_eq!(skipped.len(), 1);
        assert!(skipped[0].starts_with("artists: "));
    }

    #[test]
    fn a_good_list_passes_through_untouched() {
        let mut skipped = Vec::new();
        assert_eq!(
            tolerate("albums", Ok(vec![1, 2, 3]), &mut skipped),
            vec![1, 2, 3]
        );
        assert!(skipped.is_empty());
    }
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
        // D4: a sign-out bumps this while a load (or one of its backoff retries) is
        // still in flight, so the old account's set — or a retry of it — cannot land
        // after a new account has signed in.
        let generation = self.favorite_ids_generation;
        let library = self.services.library.clone();
        let runtime = self.services.background.clone();
        cx.spawn(async move |this, cx| {
            let result = run_through_background(runtime, async move {
                // The tracks are what the track hearts need, so their failure IS the load's
                // failure. The other three lists are best effort: one of them being refused
                // (TIDAL once rejected the artists page size) must not blank every heart.
                let tracks = library
                    .favorite_tracks()
                    .await?
                    .into_iter()
                    .map(|t| t.id)
                    .collect();
                let mut skipped = Vec::new();
                let albums = tolerate("albums", library.favorite_albums().await, &mut skipped)
                    .into_iter()
                    .map(|a| a.id)
                    .collect();
                let artists = tolerate("artists", library.favorite_artists().await, &mut skipped)
                    .into_iter()
                    .map(|a| a.id)
                    .collect();
                let playlists = tolerate("playlists", library.playlists().await, &mut skipped)
                    .into_iter()
                    .map(|p| p.id)
                    .collect();
                Ok((
                    FavoriteIds {
                        tracks,
                        albums,
                        artists,
                        playlists,
                    },
                    skipped,
                ))
            })
            .await;
            let _ = this.update(cx, |shell, cx| {
                if shell.favorite_ids_generation != generation {
                    return;
                }
                match result {
                    Ok((ids, skipped)) => {
                        shell.favorite_ids = Loadable::Ready(ids);
                        shell.pending_favorites.clear_all();
                        if let Some(first) = skipped.first() {
                            shell.show_error_toast(favorite_load_failure_toast(first), cx);
                        }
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
            target: "app_ui::favorites",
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
                            target: "app_ui::favorites",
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
        // D4: My Collection is nothing but these four lists — if it has already loaded
        // this session, a like anywhere else in the app must not leave it stale until
        // the user happens to leave and re-enter the page.
        if matches!(self.collection, Loadable::Ready(_)) {
            self.load_collection(cx);
        }
    }
}

#[cfg(test)]
mod shell_tests {
    use std::sync::Arc;

    use app_core::Library;
    use app_fakes::{FakeLibrary, FavoriteScript, Sim};
    use app_settings::{MemoryStore, SettingsHub};
    use gpui::AppContext as _;
    use gpui::base::Root;
    use gpui::component::WindowExt as _;
    use gpui::{Entity, TestAppContext, WindowAppearance};

    use super::*;

    /// A fixture track that starts out *not* favorited (`FakeLibrary`'s starter set holds
    /// three others), so a first click is an add.
    const TRACK: &str = "track-amber-static-01";

    fn shell(cx: &mut TestAppContext, library: Arc<dyn Library>) -> Entity<AppShell> {
        // The shell's text inputs read the palette as they are built, so the global has to
        // be there before the window is — the same order `crates/dunlin` opens it in.
        cx.update(|cx| {
            // `gpui::init` is the kit's own setup (its theme registry, which the text
            // inputs read); `crates/dunlin/src/main.rs` calls the same pair in this order.
            gpui::init(cx);
            crate::theme::set_theme(cx, crate::theme::Theme::dark());
        });
        let mut services = app_fakes::services();
        services.library = library;
        let settings = Arc::new(SettingsHub::load(Box::new(MemoryStore::new())));
        let mut built = None;
        // The shell lives *inside* the kit's `Root`, exactly as `gpui_kit::open_window`
        // builds it in `crates/dunlin`: that is what owns the notification layer the
        // toasts are pushed to, so a test window without it cannot show one.
        cx.add_window_view(|window, cx| {
            let shell = cx.new(|cx| {
                AppShell::new(
                    services,
                    settings,
                    WindowAppearance::Dark,
                    None,
                    None,
                    window,
                    cx,
                )
            });
            built = Some(shell.clone());
            Root::new(shell, window, cx)
        });
        built.expect("the shell entity")
    }

    fn track() -> TrackId {
        TrackId::new(TRACK)
    }

    /// How many toasts the kit's notification layer is holding. The queue in
    /// `AppShell::toasts` is empty by the time a test can read it — the window draws
    /// during `run_until_parked`, and that draw is what hands the queue to the kit — so
    /// this is where "the user was told" is actually observable. The exact wording is
    /// pinned by `favorite_message`'s own tests.
    fn toasts_shown(cx: &mut TestAppContext) -> usize {
        cx.update(|cx| {
            let handle = cx.windows().first().copied().expect("a window");
            handle
                .update(cx, |_, window, cx| window.notifications(cx).len())
                .expect("the window is open")
        })
    }

    fn clear_toasts(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let handle = cx.windows().first().copied().expect("a window");
            handle
                .update(cx, |_, window, cx| window.clear_notifications(cx))
                .expect("the window is open");
        });
    }

    #[gpui::test]
    async fn a_successful_like_keeps_the_heart_filled_and_says_nothing(cx: &mut TestAppContext) {
        let shell = shell(cx, Arc::new(FakeLibrary::new()));
        shell.update(cx, |shell, cx| shell.ensure_favorites_loaded(cx));
        cx.run_until_parked();

        shell.update(cx, |shell, cx| {
            shell.toggle_favorite_track(track(), "Amber Static", cx);
            // The heart flips before the call comes back.
            assert!(shell.is_favorite_track(&track()));
        });
        cx.run_until_parked();

        shell.read_with(cx, |shell, _| {
            assert!(shell.is_favorite_track(&track()));
            // The confirmed change lives in the cache now, not in the pending set.
            assert!(shell.pending_favorites.is_empty());
            assert!(
                matches!(&shell.favorite_ids, Loadable::Ready(ids) if ids.tracks.contains(&track()))
            );
        });
        assert_eq!(toasts_shown(cx), 0, "nothing to tell the user");
    }

    #[gpui::test]
    async fn a_refused_like_rolls_the_heart_back_and_names_the_reason(cx: &mut TestAppContext) {
        let library = Arc::new(FakeLibrary::with_sim_and_script(
            Sim::default(),
            FavoriteScript::write_error("HTTP 403 Forbidden: {\"userMessage\":\"nope\"}"),
        ));
        let shell = shell(cx, library);
        shell.update(cx, |shell, cx| shell.ensure_favorites_loaded(cx));
        cx.run_until_parked();

        shell.update(cx, |shell, cx| {
            shell.toggle_favorite_track(track(), "Amber Static", cx);
            assert!(shell.is_favorite_track(&track()));
        });
        cx.run_until_parked();

        shell.read_with(cx, |shell, _| {
            assert!(!shell.is_favorite_track(&track()), "the heart rolled back");
            assert!(shell.pending_favorites.is_empty());
        });
        assert_eq!(toasts_shown(cx), 1, "the refusal was shown, not swallowed");
    }

    #[gpui::test]
    async fn a_click_while_the_id_set_is_still_loading_is_not_a_silent_no_op(
        cx: &mut TestAppContext,
    ) {
        let shell = shell(cx, Arc::new(FakeLibrary::new()));
        shell.update(cx, |shell, cx| {
            // What a click lands in before the first load has come back.
            shell.favorite_ids = Loadable::Loading;
            shell.toggle_favorite_track(track(), "Amber Static", cx);
            assert!(
                shell.is_favorite_track(&track()),
                "the heart flips even without a Ready cache"
            );
        });
        cx.run_until_parked();

        shell.read_with(cx, |shell, _| {
            // The successful call triggered a reload, and the reloaded set — the fake
            // library's own, now holding the added track — is what the heart shows.
            assert!(
                matches!(&shell.favorite_ids, Loadable::Ready(ids) if ids.tracks.contains(&track()))
            );
            assert!(shell.is_favorite_track(&track()));
        });
        assert_eq!(toasts_shown(cx), 0, "nothing to tell the user");
    }

    #[gpui::test]
    async fn a_failed_id_load_is_retried_and_the_third_try_lands(cx: &mut TestAppContext) {
        let library = Arc::new(FakeLibrary::with_sim_and_script(
            Sim::default(),
            FavoriteScript::load_failures(2),
        ));
        let shell = shell(cx, library);
        shell.update(cx, |shell, cx| shell.ensure_favorites_loaded(cx));
        cx.run_until_parked();

        shell.read_with(cx, |shell, _| {
            assert!(matches!(shell.favorite_ids, Loadable::Failed { .. }));
        });
        assert_eq!(
            toasts_shown(cx),
            0,
            "a retry is coming, so nothing is said yet"
        );

        cx.executor().advance_clock(Duration::from_millis(500));
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(1_500));
        cx.run_until_parked();

        shell.read_with(cx, |shell, _| {
            assert!(matches!(shell.favorite_ids, Loadable::Ready(_)));
        });
        assert_eq!(toasts_shown(cx), 0, "a retry that lands says nothing");
    }

    #[gpui::test]
    async fn an_id_load_that_keeps_failing_says_so_once_and_retries_on_the_collection_page(
        cx: &mut TestAppContext,
    ) {
        let library = Arc::new(FakeLibrary::with_sim_and_script(
            Sim::default(),
            FavoriteScript::load_failures(u32::MAX),
        ));
        let shell = shell(cx, library);
        shell.update(cx, |shell, cx| shell.ensure_favorites_loaded(cx));
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(500));
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(1_500));
        cx.run_until_parked();

        assert_eq!(toasts_shown(cx), 1, "one toast for one failed load");

        // Opening the Collection page asks again: a fourth load, and a second toast.
        clear_toasts(cx);
        shell.update(cx, |shell, cx| {
            shell.navigate(crate::nav::NavAction::GoCollection, cx);
        });
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(500));
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(1_500));
        cx.run_until_parked();

        assert_eq!(toasts_shown(cx), 1, "the page retry said so again");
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
