use std::sync::Mutex;

use app_core::{Album, Artist, BoxFuture, CoreError, Library, Playlist, Track, TrackId};

use crate::data::{build_albums, build_artists, build_playlists, build_tracks};
use crate::sim::Sim;

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// An in-memory `Library` with a starter set of favorites, backed by the fixture
/// data, with an optional simulated delay/failure (see `Sim`).
pub struct FakeLibrary {
    favorite_track_ids: Mutex<Vec<TrackId>>,
    sim: Sim,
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
        let starter = [
            "track-amber-static-03",
            "track-nocturne-engines-01",
            "track-bluebird-lane-01",
        ]
        .into_iter()
        .map(TrackId::new)
        .collect();
        Self {
            favorite_track_ids: Mutex::new(starter),
            sim,
        }
    }
}

impl Library for FakeLibrary {
    fn favorite_tracks(&self) -> BoxFuture<'_, Result<Vec<Track>, CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            sim.check().await?;
            let favorites = lock(&self.favorite_track_ids).clone();
            Ok(build_tracks()
                .into_iter()
                .filter(|t| favorites.contains(&t.id))
                .collect())
        })
    }

    fn favorite_albums(&self) -> BoxFuture<'_, Result<Vec<Album>, CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            sim.check().await?;
            Ok(build_albums().into_iter().take(3).collect())
        })
    }

    fn favorite_artists(&self) -> BoxFuture<'_, Result<Vec<Artist>, CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            sim.check().await?;
            Ok(build_artists().into_iter().take(2).collect())
        })
    }

    fn playlists(&self) -> BoxFuture<'_, Result<Vec<Playlist>, CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            sim.check().await?;
            Ok(build_playlists())
        })
    }

    fn add_favorite_track(&self, id: TrackId) -> BoxFuture<'_, Result<(), CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            sim.check().await?;
            let mut favorites = lock(&self.favorite_track_ids);
            if !favorites.contains(&id) {
                favorites.push(id);
            }
            Ok(())
        })
    }

    fn remove_favorite_track(&self, id: TrackId) -> BoxFuture<'_, Result<(), CoreError>> {
        let sim = self.sim;
        Box::pin(async move {
            sim.check().await?;
            lock(&self.favorite_track_ids).retain(|existing| existing != &id);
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
        assert_eq!(pollster::block_on(library.playlists()).unwrap().len(), 4);
    }
}
