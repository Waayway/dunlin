use std::sync::Mutex;

use app_core::{Album, CoreError, Library, Playlist, Track, TrackId};

use crate::data::{build_albums, build_playlists, build_tracks};

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// An in-memory `Library` with a starter set of favorites, backed by the fixture data.
pub struct FakeLibrary {
    favorite_track_ids: Mutex<Vec<TrackId>>,
}

impl Default for FakeLibrary {
    fn default() -> Self {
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
        }
    }
}

impl FakeLibrary {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Library for FakeLibrary {
    async fn favorite_tracks(&self) -> Result<Vec<Track>, CoreError> {
        let favorites = lock(&self.favorite_track_ids).clone();
        Ok(build_tracks()
            .into_iter()
            .filter(|t| favorites.contains(&t.id))
            .collect())
    }

    async fn favorite_albums(&self) -> Result<Vec<Album>, CoreError> {
        Ok(build_albums().into_iter().take(3).collect())
    }

    async fn playlists(&self) -> Result<Vec<Playlist>, CoreError> {
        Ok(build_playlists())
    }

    async fn add_favorite_track(&self, id: &TrackId) -> Result<(), CoreError> {
        let mut favorites = lock(&self.favorite_track_ids);
        if !favorites.contains(id) {
            favorites.push(id.clone());
        }
        Ok(())
    }

    async fn remove_favorite_track(&self, id: &TrackId) -> Result<(), CoreError> {
        lock(&self.favorite_track_ids).retain(|existing| existing != id);
        Ok(())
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

        pollster::block_on(library.add_favorite_track(&id)).unwrap();
        let favorites = pollster::block_on(library.favorite_tracks()).unwrap();
        assert!(favorites.iter().any(|t| t.id == id));

        pollster::block_on(library.remove_favorite_track(&id)).unwrap();
        let favorites = pollster::block_on(library.favorite_tracks()).unwrap();
        assert!(!favorites.iter().any(|t| t.id == id));
    }

    #[test]
    fn playlists_match_the_fixture_count() {
        let library = FakeLibrary::new();
        assert_eq!(pollster::block_on(library.playlists()).unwrap().len(), 4);
    }
}
