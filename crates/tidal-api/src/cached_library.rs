//! One load of each library list, shared by everyone who asks for it within a minute.
//!
//! The Collection page and the heart cache (`app_ui::favorite_action`) both want the whole
//! favourite-tracks list the moment the app opens, and each used to download it on its own:
//! a 1,144-track list is 16 requests and about three seconds, twice. [`CachedLibrary`] wraps
//! any [`Library`] so the second caller gets the first caller's answer.
//!
//! Three rules keep it honest:
//!
//! * **One request in flight per list.** A caller that arrives while another is downloading
//!   the same list waits for it instead of starting a second download (each list's slot is
//!   locked across the fetch), then reads what was stored.
//! * **Every change drops what it could have changed.** Liking a track forgets the tracks
//!   list, creating a playlist forgets the playlists list, and so on, whether the call
//!   succeeded or not (a failure may still have landed on the server). A fetch that was in
//!   flight when the change finished is waited for and then discarded, never kept.
//! * **Failures are never kept**, and nothing is kept for longer than [`LIBRARY_CACHE_TTL`],
//!   so a change made on another device shows up within a minute.

use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, Instant};

use app_core::{
    Album, AlbumId, Artist, ArtistId, BoxFuture, CoreError, Library, Playlist, PlaylistId, Track,
    TrackId,
};
use tokio::sync::Mutex;

/// How long a loaded list is reused.
pub const LIBRARY_CACHE_TTL: Duration = Duration::from_secs(60);

/// What one list has loaded, and when.
struct Slot<T> {
    held: Mutex<Option<(Instant, Vec<T>)>>,
}

impl<T: Clone> Slot<T> {
    fn new() -> Self {
        Self {
            held: Mutex::new(None),
        }
    }

    /// The stored list if it is younger than `ttl`, otherwise whatever `fetch` returns (and
    /// stores it). The lock is held across `fetch`: that is what makes a second caller wait
    /// for the first instead of downloading the list again.
    async fn get(
        &self,
        ttl: Duration,
        fetch: impl Future<Output = Result<Vec<T>, CoreError>>,
    ) -> Result<Vec<T>, CoreError> {
        let mut held = self.held.lock().await;
        if let Some((loaded_at, items)) = held.as_ref()
            && loaded_at.elapsed() < ttl
        {
            return Ok(items.clone());
        }
        let items = fetch.await?;
        *held = Some((Instant::now(), items.clone()));
        Ok(items)
    }

    /// Throws the stored list away (after waiting for a fetch that is still running).
    async fn forget(&self) {
        *self.held.lock().await = None;
    }
}

/// A [`Library`] that loads each list once per [`LIBRARY_CACHE_TTL`].
pub struct CachedLibrary {
    inner: Arc<dyn Library>,
    ttl: Duration,
    tracks: Slot<Track>,
    albums: Slot<Album>,
    artists: Slot<Artist>,
    playlists: Slot<Playlist>,
}

impl CachedLibrary {
    pub fn new(inner: Arc<dyn Library>) -> Self {
        Self::with_ttl(inner, LIBRARY_CACHE_TTL)
    }

    pub fn with_ttl(inner: Arc<dyn Library>, ttl: Duration) -> Self {
        Self {
            inner,
            ttl,
            tracks: Slot::new(),
            albums: Slot::new(),
            artists: Slot::new(),
            playlists: Slot::new(),
        }
    }
}

impl Library for CachedLibrary {
    fn favorite_tracks(&self) -> BoxFuture<'_, Result<Vec<Track>, CoreError>> {
        Box::pin(async move {
            self.tracks
                .get(self.ttl, self.inner.favorite_tracks())
                .await
        })
    }

    fn favorite_albums(&self) -> BoxFuture<'_, Result<Vec<Album>, CoreError>> {
        Box::pin(async move {
            self.albums
                .get(self.ttl, self.inner.favorite_albums())
                .await
        })
    }

    fn favorite_artists(&self) -> BoxFuture<'_, Result<Vec<Artist>, CoreError>> {
        Box::pin(async move {
            self.artists
                .get(self.ttl, self.inner.favorite_artists())
                .await
        })
    }

    fn playlists(&self) -> BoxFuture<'_, Result<Vec<Playlist>, CoreError>> {
        Box::pin(async move { self.playlists.get(self.ttl, self.inner.playlists()).await })
    }

    fn add_favorite_track(&self, id: TrackId) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let result = self.inner.add_favorite_track(id).await;
            self.tracks.forget().await;
            result
        })
    }

    fn remove_favorite_track(&self, id: TrackId) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let result = self.inner.remove_favorite_track(id).await;
            self.tracks.forget().await;
            result
        })
    }

    fn add_favorite_album(&self, id: AlbumId) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let result = self.inner.add_favorite_album(id).await;
            self.albums.forget().await;
            result
        })
    }

    fn remove_favorite_album(&self, id: AlbumId) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let result = self.inner.remove_favorite_album(id).await;
            self.albums.forget().await;
            result
        })
    }

    fn add_favorite_artist(&self, id: ArtistId) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let result = self.inner.add_favorite_artist(id).await;
            self.artists.forget().await;
            result
        })
    }

    fn remove_favorite_artist(&self, id: ArtistId) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let result = self.inner.remove_favorite_artist(id).await;
            self.artists.forget().await;
            result
        })
    }

    fn add_favorite_playlist(&self, id: PlaylistId) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let result = self.inner.add_favorite_playlist(id).await;
            self.playlists.forget().await;
            result
        })
    }

    fn remove_favorite_playlist(&self, id: PlaylistId) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let result = self.inner.remove_favorite_playlist(id).await;
            self.playlists.forget().await;
            result
        })
    }

    fn create_playlist(
        &self,
        title: String,
        description: String,
        public: bool,
    ) -> BoxFuture<'_, Result<Playlist, CoreError>> {
        Box::pin(async move {
            let result = self.inner.create_playlist(title, description, public).await;
            self.playlists.forget().await;
            result
        })
    }

    fn add_tracks_to_playlist(
        &self,
        playlist: PlaylistId,
        tracks: Vec<TrackId>,
    ) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let result = self.inner.add_tracks_to_playlist(playlist, tracks).await;
            // The playlists list carries each playlist's track count.
            self.playlists.forget().await;
            result
        })
    }

    fn remove_track_from_playlist(
        &self,
        playlist: PlaylistId,
        index: usize,
    ) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let result = self.inner.remove_track_from_playlist(playlist, index).await;
            self.playlists.forget().await;
            result
        })
    }

    fn delete_playlist(&self, playlist: PlaylistId) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let result = self.inner.delete_playlist(playlist).await;
            self.playlists.forget().await;
            result
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use super::*;

    /// How often each list was actually downloaded, and whether the next list call fails.
    #[derive(Default)]
    struct Counting {
        tracks: AtomicUsize,
        albums: AtomicUsize,
        artists: AtomicUsize,
        playlists: AtomicUsize,
        fail_next: AtomicBool,
    }

    impl Counting {
        fn count(&self, counter: &AtomicUsize) -> Result<(), CoreError> {
            counter.fetch_add(1, Ordering::SeqCst);
            if self.fail_next.swap(false, Ordering::SeqCst) {
                Err(CoreError::Network("simulated".into()))
            } else {
                Ok(())
            }
        }
    }

    macro_rules! unit_calls {
        ($($name:ident($($arg:ident: $ty:ty),*)),* $(,)?) => {
            $(fn $name(&self $(, $arg: $ty)*) -> BoxFuture<'_, Result<(), CoreError>> {
                $(let _ = $arg;)*
                Box::pin(async { Ok(()) })
            })*
        };
    }

    impl Library for Counting {
        fn favorite_tracks(&self) -> BoxFuture<'_, Result<Vec<Track>, CoreError>> {
            // Pending once, like a real network call: without it the fake download finishes
            // inside the first poll and two "simultaneous" callers never overlap.
            Box::pin(async {
                yield_once().await;
                self.count(&self.tracks).map(|()| Vec::new())
            })
        }
        fn favorite_albums(&self) -> BoxFuture<'_, Result<Vec<Album>, CoreError>> {
            Box::pin(async { self.count(&self.albums).map(|()| Vec::new()) })
        }
        fn favorite_artists(&self) -> BoxFuture<'_, Result<Vec<Artist>, CoreError>> {
            Box::pin(async { self.count(&self.artists).map(|()| Vec::new()) })
        }
        fn playlists(&self) -> BoxFuture<'_, Result<Vec<Playlist>, CoreError>> {
            Box::pin(async { self.count(&self.playlists).map(|()| Vec::new()) })
        }
        unit_calls!(
            add_favorite_track(id: TrackId),
            remove_favorite_track(id: TrackId),
            add_favorite_album(id: AlbumId),
            remove_favorite_album(id: AlbumId),
            add_favorite_artist(id: ArtistId),
            remove_favorite_artist(id: ArtistId),
            add_favorite_playlist(id: PlaylistId),
            remove_favorite_playlist(id: PlaylistId),
            add_tracks_to_playlist(playlist: PlaylistId, tracks: Vec<TrackId>),
            remove_track_from_playlist(playlist: PlaylistId, index: usize),
            delete_playlist(playlist: PlaylistId),
        );
        fn create_playlist(
            &self,
            _title: String,
            _description: String,
            _public: bool,
        ) -> BoxFuture<'_, Result<Playlist, CoreError>> {
            Box::pin(async { Err(CoreError::Other("not needed here".into())) })
        }
    }

    fn cached(ttl: Duration) -> (Arc<Counting>, CachedLibrary) {
        let counting = Arc::new(Counting::default());
        let library = CachedLibrary::with_ttl(counting.clone(), ttl);
        (counting, library)
    }

    const LONG: Duration = Duration::from_secs(3600);

    /// Returns `Pending` once (waking itself), then `Ready`.
    async fn yield_once() {
        let mut yielded = false;
        std::future::poll_fn(|cx| {
            if yielded {
                std::task::Poll::Ready(())
            } else {
                yielded = true;
                cx.waker().wake_by_ref();
                std::task::Poll::Pending
            }
        })
        .await;
    }

    #[test]
    fn a_second_ask_within_the_ttl_downloads_nothing() {
        let (counting, library) = cached(LONG);
        pollster::block_on(async {
            assert!(library.favorite_tracks().await.is_ok());
            assert!(library.favorite_tracks().await.is_ok());
            assert!(library.favorite_albums().await.is_ok());
            assert!(library.favorite_albums().await.is_ok());
        });
        assert_eq!(counting.tracks.load(Ordering::SeqCst), 1);
        assert_eq!(counting.albums.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn two_callers_at_once_share_one_download() {
        let (counting, library) = cached(LONG);
        let (a, b) = pollster::block_on(async {
            futures_pair(library.favorite_tracks(), library.favorite_tracks()).await
        });
        assert!(a.is_ok() && b.is_ok());
        assert_eq!(counting.tracks.load(Ordering::SeqCst), 1);
    }

    /// Polls two futures to completion on one thread, in order of readiness.
    async fn futures_pair<A, B>(a: A, b: B) -> (A::Output, B::Output)
    where
        A: Future + Unpin,
        B: Future + Unpin,
    {
        let (mut a, mut b) = (a, b);
        let (mut out_a, mut out_b) = (None, None);
        std::future::poll_fn(|cx| {
            use std::task::Poll;
            if out_a.is_none()
                && let Poll::Ready(value) = std::pin::Pin::new(&mut a).poll(cx)
            {
                out_a = Some(value);
            }
            if out_b.is_none()
                && let Poll::Ready(value) = std::pin::Pin::new(&mut b).poll(cx)
            {
                out_b = Some(value);
            }
            if out_a.is_some() && out_b.is_some() {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await;
        match (out_a, out_b) {
            (Some(a), Some(b)) => (a, b),
            _ => unreachable!("poll_fn only finishes once both are set"),
        }
    }

    #[test]
    fn an_expired_list_is_downloaded_again() {
        let (counting, library) = cached(Duration::ZERO);
        pollster::block_on(async {
            assert!(library.favorite_tracks().await.is_ok());
            assert!(library.favorite_tracks().await.is_ok());
        });
        assert_eq!(counting.tracks.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_failure_is_not_kept() {
        let (counting, library) = cached(LONG);
        counting.fail_next.store(true, Ordering::SeqCst);
        pollster::block_on(async {
            assert!(library.favorite_tracks().await.is_err());
            assert!(library.favorite_tracks().await.is_ok());
            assert!(library.favorite_tracks().await.is_ok());
        });
        assert_eq!(counting.tracks.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn liking_a_track_forgets_the_tracks_and_only_the_tracks() {
        let (counting, library) = cached(LONG);
        pollster::block_on(async {
            let _ = library.favorite_tracks().await;
            let _ = library.favorite_albums().await;
            let _ = library.add_favorite_track(TrackId::new("t")).await;
            let _ = library.favorite_tracks().await;
            let _ = library.favorite_albums().await;
        });
        assert_eq!(counting.tracks.load(Ordering::SeqCst), 2, "tracks reloaded");
        assert_eq!(counting.albums.load(Ordering::SeqCst), 1, "albums kept");
    }

    #[test]
    fn every_change_forgets_what_it_could_have_changed() {
        let (counting, library) = cached(LONG);
        pollster::block_on(async {
            for change in 0..7 {
                let _ = library.favorite_albums().await;
                let _ = library.favorite_artists().await;
                let _ = library.playlists().await;
                match change {
                    0 => drop(library.remove_favorite_album(AlbumId::new("a")).await),
                    1 => drop(library.add_favorite_artist(ArtistId::new("a")).await),
                    2 => drop(library.add_favorite_playlist(PlaylistId::new("p")).await),
                    3 => drop(library.delete_playlist(PlaylistId::new("p")).await),
                    4 => drop(
                        library
                            .add_tracks_to_playlist(PlaylistId::new("p"), Vec::new())
                            .await,
                    ),
                    5 => drop(
                        library
                            .remove_track_from_playlist(PlaylistId::new("p"), 0)
                            .await,
                    ),
                    _ => drop(
                        library
                            .create_playlist("t".into(), String::new(), false)
                            .await,
                    ),
                }
            }
        });
        // Seven rounds, each reading all three lists. Round 0 loads everything; a change
        // forgets exactly one list, which the NEXT round reloads: albums once (change 0),
        // artists once (change 1), playlists on every later round (changes 2-6 all touch
        // the playlists list, the last one with no round after it).
        assert_eq!(counting.albums.load(Ordering::SeqCst), 2);
        assert_eq!(counting.artists.load(Ordering::SeqCst), 2);
        assert_eq!(counting.playlists.load(Ordering::SeqCst), 5);
    }
}
