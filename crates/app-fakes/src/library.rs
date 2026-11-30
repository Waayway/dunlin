use std::sync::Mutex;

use app_core::{
    Album, AlbumId, Artist, ArtistId, BoxFuture, CoreError, Library, Playlist, PlaylistId, Track,
    TrackId,
};

use crate::data::{
    build_albums, build_artists, build_many_playlists, build_playlists, build_tracks,
};
use crate::favorite_script::FavoriteScript;
use crate::sim::Sim;

/// `DUNLIN_FAKE_MANY_PLAYLISTS` (any value): swaps the usual 5 fixture playlists for 30
/// generated ones, to screenshot the "Add to playlist" submenu scrolling inside the
/// viewport instead of overflowing it — see `build_many_playlists`. Test-only; not a
/// real setting, so it is an env var rather than a `Cli`/`Sim` field.
fn playlists_source() -> Vec<Playlist> {
    if std::env::var_os("DUNLIN_FAKE_MANY_PLAYLISTS").is_some() {
        build_many_playlists(30)
    } else {
        build_playlists()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// A toggleable set of favorited ids, the same shape for tracks, albums, artists and
/// playlists — one small generic type instead of four copies of `Mutex<Vec<Id>>` plus
/// add/remove/contains.
struct FavoriteSet<Id> {
    ids: Mutex<Vec<Id>>,
}

impl<Id: Clone + PartialEq> FavoriteSet<Id> {
    fn new(starter: Vec<Id>) -> Self {
        Self {
            ids: Mutex::new(starter),
        }
    }

    fn snapshot(&self) -> Vec<Id> {
        lock(&self.ids).clone()
    }

    fn add(&self, id: Id) {
        let mut ids = lock(&self.ids);
        if !ids.contains(&id) {
            ids.push(id);
        }
    }

    fn remove(&self, id: &Id) {
        lock(&self.ids).retain(|existing| existing != id);
    }
}

/// An in-memory `Library` with a starter set of favorites, backed by the fixture
/// data, with an optional simulated delay/failure (see `Sim`).
pub struct FakeLibrary {
    favorite_track_ids: FavoriteSet<TrackId>,
    favorite_album_ids: FavoriteSet<AlbumId>,
    favorite_artist_ids: FavoriteSet<ArtistId>,
    favorite_playlist_ids: FavoriteSet<PlaylistId>,
    /// Playlists created through `create_playlist`, on top of the fixtures, plus the
    /// track-count edits `add_tracks_to_playlist`/`remove_track_from_playlist` make —
    /// so the sidebar visibly changes after an edit in `--fake` mode.
    created: Mutex<Vec<Playlist>>,
    edits: Mutex<Vec<(PlaylistId, i64)>>,
    deleted: Mutex<Vec<PlaylistId>>,
    sim: Sim,
    /// What the favorite calls in particular should do (`FavoriteScript`), on top of
    /// `sim`, which applies to every call this library has.
    script: FavoriteScript,
    /// How many scripted id-load failures are still owed.
    load_failures_left: Mutex<u32>,
}

impl Default for FakeLibrary {
    fn default() -> Self {
        Self::with_sim(Sim::default())
    }
}

impl FakeLibrary {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_sim(sim: Sim) -> Self {
        Self::with_sim_and_script(sim, FavoriteScript::default())
    }

    /// The favorites' own failure/slow-load modes, for `--fake-favorite-error` and for
    /// `app-ui`'s unit tests of the heart.
    pub fn with_sim_and_script(sim: Sim, script: FavoriteScript) -> Self {
        let starter_tracks = [
            "track-amber-static-03",
            "track-nocturne-engines-01",
            "track-bluebird-lane-01",
        ]
        .into_iter()
        .map(TrackId::new)
        .collect();
        let starter_albums = build_albums().into_iter().take(3).map(|a| a.id).collect();
        let starter_artists = build_artists().into_iter().take(2).map(|a| a.id).collect();
        // Every fixture playlist starts favorited, matching `playlists()`'s pre-step-4
        // behavior of returning all of them unconditionally.
        let starter_playlists = playlists_source().into_iter().map(|p| p.id).collect();
        Self {
            favorite_track_ids: FavoriteSet::new(starter_tracks),
            favorite_album_ids: FavoriteSet::new(starter_albums),
            favorite_artist_ids: FavoriteSet::new(starter_artists),
            favorite_playlist_ids: FavoriteSet::new(starter_playlists),
            created: Mutex::new(Vec::new()),
            edits: Mutex::new(Vec::new()),
            deleted: Mutex::new(Vec::new()),
            sim,
            load_failures_left: Mutex::new(script.load_failures),
            script,
        }
    }

    /// The scripted delay and failure for one favorite id-list call. Counts down, so
    /// `load_failures: 2` means the third try is the one that lands.
    async fn script_load(&self) -> Result<(), CoreError> {
        if let Some(delay) = self.script.load_delay {
            crate::sim::sleep(delay).await;
        }
        let mut left = lock(&self.load_failures_left);
        if *left > 0 {
            *left -= 1;
            return Err(CoreError::Unavailable(
                "simulated favorites load failure".to_string(),
            ));
        }
        Ok(())
    }

    /// The scripted refusal for one favorite add/remove (`--fake-favorite-error`).
    fn script_write(&self) -> Result<(), CoreError> {
        match &self.script.write_error {
            Some(message) => Err(CoreError::Other(message.clone())),
            None => Ok(()),
        }
    }

    /// The fixtures plus anything created, minus anything deleted, with the track-count
    /// edits applied — what `playlists()` filters by favorites.
    fn all_playlists(&self) -> Vec<Playlist> {
        let deleted = lock(&self.deleted).clone();
        let edits = lock(&self.edits).clone();
        playlists_source()
            .into_iter()
            .chain(lock(&self.created).iter().cloned())
            .filter(|playlist| !deleted.contains(&playlist.id))
            .map(|mut playlist| {
                let delta: i64 = edits
                    .iter()
                    .filter(|(id, _)| *id == playlist.id)
                    .map(|(_, delta)| delta)
                    .sum();
                playlist.track_count = (playlist.track_count as i64 + delta).max(0) as u32;
                playlist
            })
            .collect()
    }
}

impl Library for FakeLibrary {
    fn favorite_tracks(&self) -> BoxFuture<'_, Result<Vec<Track>, CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            self.script_load().await?;
            sim.check().await?;
            let favorites = self.favorite_track_ids.snapshot();
            Ok(build_tracks()
                .into_iter()
                .filter(|t| favorites.contains(&t.id))
                .collect())
        })
    }

    fn favorite_albums(&self) -> BoxFuture<'_, Result<Vec<Album>, CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            self.script_load().await?;
            sim.check().await?;
            let favorites = self.favorite_album_ids.snapshot();
            Ok(build_albums()
                .into_iter()
                .filter(|a| favorites.contains(&a.id))
                .collect())
        })
    }

    fn favorite_artists(&self) -> BoxFuture<'_, Result<Vec<Artist>, CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            self.script_load().await?;
            sim.check().await?;
            let favorites = self.favorite_artist_ids.snapshot();
            Ok(build_artists()
                .into_iter()
                .filter(|a| favorites.contains(&a.id))
                .collect())
        })
    }

    fn playlists(&self) -> BoxFuture<'_, Result<Vec<Playlist>, CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            self.script_load().await?;
            sim.check().await?;
            let favorites = self.favorite_playlist_ids.snapshot();
            Ok(self
                .all_playlists()
                .into_iter()
                .filter(|p| favorites.contains(&p.id))
                .collect())
        })
    }

    fn add_favorite_track(&self, id: TrackId) -> BoxFuture<'_, Result<(), CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            sim.check().await?;
            self.script_write()?;
            self.favorite_track_ids.add(id);
            Ok(())
        })
    }

    fn remove_favorite_track(&self, id: TrackId) -> BoxFuture<'_, Result<(), CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            sim.check().await?;
            self.script_write()?;
            self.favorite_track_ids.remove(&id);
            Ok(())
        })
    }

    fn add_favorite_album(&self, id: AlbumId) -> BoxFuture<'_, Result<(), CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            sim.check().await?;
            self.script_write()?;
            self.favorite_album_ids.add(id);
            Ok(())
        })
    }

    fn remove_favorite_album(&self, id: AlbumId) -> BoxFuture<'_, Result<(), CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            sim.check().await?;
            self.script_write()?;
            self.favorite_album_ids.remove(&id);
            Ok(())
        })
    }

    fn add_favorite_artist(&self, id: ArtistId) -> BoxFuture<'_, Result<(), CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            sim.check().await?;
            self.script_write()?;
            self.favorite_artist_ids.add(id);
            Ok(())
        })
    }

    fn remove_favorite_artist(&self, id: ArtistId) -> BoxFuture<'_, Result<(), CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            sim.check().await?;
            self.script_write()?;
            self.favorite_artist_ids.remove(&id);
            Ok(())
        })
    }

    fn add_favorite_playlist(&self, id: PlaylistId) -> BoxFuture<'_, Result<(), CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            sim.check().await?;
            self.script_write()?;
            self.favorite_playlist_ids.add(id);
            Ok(())
        })
    }

    fn remove_favorite_playlist(&self, id: PlaylistId) -> BoxFuture<'_, Result<(), CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            sim.check().await?;
            self.script_write()?;
            self.favorite_playlist_ids.remove(&id);
            Ok(())
        })
    }

    fn create_playlist(
        &self,
        title: String,
        description: String,
        public: bool,
    ) -> BoxFuture<'_, Result<Playlist, CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            sim.check().await?;
            let id = PlaylistId::new(format!(
                "playlist-created-{}",
                lock(&self.created).len() + 1
            ));
            let playlist = Playlist {
                id: id.clone(),
                name: title,
                track_ids: Vec::new(),
                cover: None,
                creator: Some("Fake User".to_string()),
                track_count: 0,
                description: (!description.is_empty()).then_some(description),
            };
            lock(&self.created).push(playlist.clone());
            // A playlist the user just made is theirs, so it shows in the sidebar (which
            // lists `playlists()`, i.e. the favorited ones) right away. `public` has no
            // visible effect on fakes; it is passed through to the real API only.
            let _ = public;
            self.favorite_playlist_ids.add(id);
            Ok(playlist)
        })
    }

    fn add_tracks_to_playlist(
        &self,
        playlist: PlaylistId,
        tracks: Vec<TrackId>,
    ) -> BoxFuture<'_, Result<(), CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            sim.check().await?;
            lock(&self.edits).push((playlist, tracks.len() as i64));
            Ok(())
        })
    }

    fn remove_track_from_playlist(
        &self,
        playlist: PlaylistId,
        _index: usize,
    ) -> BoxFuture<'_, Result<(), CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            sim.check().await?;
            lock(&self.edits).push((playlist, -1));
            Ok(())
        })
    }

    fn delete_playlist(&self, playlist: PlaylistId) -> BoxFuture<'_, Result<(), CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            sim.check().await?;
            lock(&self.deleted).push(playlist);
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_with_a_few_favorites() {
        let library = FakeLibrary::new();
        let favorites = pollster::block_on(library.favorite_tracks()).unwrap();
        assert_eq!(favorites.len(), 3);
    }

    #[test]
    fn add_and_remove_favorite_round_trips() {
        let library = FakeLibrary::new();
        let id = TrackId::new("track-gravel-hymn-02");

        pollster::block_on(library.add_favorite_track(id.clone())).unwrap();
        let favorites = pollster::block_on(library.favorite_tracks()).unwrap();
        assert!(favorites.iter().any(|t| t.id == id));

        pollster::block_on(library.remove_favorite_track(id.clone())).unwrap();
        let favorites = pollster::block_on(library.favorite_tracks()).unwrap();
        assert!(!favorites.iter().any(|t| t.id == id));
    }

    #[test]
    fn playlists_match_the_fixture_count() {
        let library = FakeLibrary::new();
        assert_eq!(pollster::block_on(library.playlists()).unwrap().len(), 9);
    }

    #[test]
    fn starts_with_a_few_favorite_albums_and_artists() {
        let library = FakeLibrary::new();
        assert_eq!(
            pollster::block_on(library.favorite_albums()).unwrap().len(),
            3
        );
        assert_eq!(
            pollster::block_on(library.favorite_artists())
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn add_and_remove_favorite_album_round_trips() {
        let library = FakeLibrary::new();
        let id = AlbumId::new("album-gravel-hymn");
        assert!(
            !pollster::block_on(library.favorite_albums())
                .unwrap()
                .iter()
                .any(|a| a.id == id)
        );

        pollster::block_on(library.add_favorite_album(id.clone())).unwrap();
        assert!(
            pollster::block_on(library.favorite_albums())
                .unwrap()
                .iter()
                .any(|a| a.id == id)
        );

        pollster::block_on(library.remove_favorite_album(id.clone())).unwrap();
        assert!(
            !pollster::block_on(library.favorite_albums())
                .unwrap()
                .iter()
                .any(|a| a.id == id)
        );
    }

    #[test]
    fn add_and_remove_favorite_artist_round_trips() {
        let library = FakeLibrary::new();
        let id = ArtistId::new("artist-glass-horizon");

        pollster::block_on(library.add_favorite_artist(id.clone())).unwrap();
        assert!(
            pollster::block_on(library.favorite_artists())
                .unwrap()
                .iter()
                .any(|a| a.id == id)
        );

        pollster::block_on(library.remove_favorite_artist(id.clone())).unwrap();
        assert!(
            !pollster::block_on(library.favorite_artists())
                .unwrap()
                .iter()
                .any(|a| a.id == id)
        );
    }

    #[test]
    fn a_created_playlist_shows_up_in_the_list() {
        let library = FakeLibrary::new();
        let before = pollster::block_on(library.playlists()).unwrap().len();

        let created = pollster::block_on(library.create_playlist(
            "Night Drive".to_string(),
            "Late night only.".to_string(),
            false,
        ))
        .unwrap();
        assert_eq!(created.name, "Night Drive");
        assert_eq!(created.track_count, 0);

        let after = pollster::block_on(library.playlists()).unwrap();
        assert_eq!(after.len(), before + 1);
        assert!(after.iter().any(|p| p.id == created.id));
    }

    #[test]
    fn adding_and_removing_tracks_moves_the_track_count() {
        let library = FakeLibrary::new();
        let id = PlaylistId::new("playlist-deep-focus");
        let before = pollster::block_on(library.playlists())
            .unwrap()
            .into_iter()
            .find(|p| p.id == id)
            .unwrap()
            .track_count;

        pollster::block_on(
            library.add_tracks_to_playlist(id.clone(), vec![TrackId::new("track-gravel-hymn-02")]),
        )
        .unwrap();
        let count = |library: &FakeLibrary| {
            pollster::block_on(library.playlists())
                .unwrap()
                .into_iter()
                .find(|p| p.id == id)
                .unwrap()
                .track_count
        };
        assert_eq!(count(&library), before + 1);

        pollster::block_on(library.remove_track_from_playlist(id.clone(), 0)).unwrap();
        assert_eq!(count(&library), before);
    }

    #[test]
    fn a_deleted_playlist_disappears_from_the_list() {
        let library = FakeLibrary::new();
        let id = PlaylistId::new("playlist-deep-focus");
        pollster::block_on(library.delete_playlist(id.clone())).unwrap();
        assert!(
            !pollster::block_on(library.playlists())
                .unwrap()
                .iter()
                .any(|p| p.id == id)
        );
    }

    #[test]
    fn add_and_remove_favorite_playlist_round_trips() {
        let library = FakeLibrary::new();
        let id = PlaylistId::new("playlist-deep-focus");

        pollster::block_on(library.remove_favorite_playlist(id.clone())).unwrap();
        assert!(
            !pollster::block_on(library.playlists())
                .unwrap()
                .iter()
                .any(|p| p.id == id)
        );

        pollster::block_on(library.add_favorite_playlist(id.clone())).unwrap();
        assert!(
            pollster::block_on(library.playlists())
                .unwrap()
                .iter()
                .any(|p| p.id == id)
        );
    }
}
