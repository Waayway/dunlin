use std::collections::HashMap;
use std::sync::Mutex;

use app_core::{Track, TrackId};

/// Every track the facade has handed out, by id.
///
/// The facade's playback calls take track *ids* (that is what the Kotlin and Swift
/// contracts want and what survives an FFI boundary cheaply), but `app_core::Player`
/// takes whole `Track`s — and `app_core::Catalog` has no "fetch one track by id"
/// method, deliberately: nothing in the app has ever needed one, because a track is
/// always already on screen before it can be pressed.
///
/// So this is the translation: every catalog, library and history call remembers what it
/// returned, and `play`/`enqueue` resolve their ids out of it. An id that was never
/// returned is [`FacadeError::TrackNotLoaded`](crate::FacadeError::TrackNotLoaded)
/// rather than a silent empty queue.
///
/// Bounded by what a session has browsed, which is the same order of magnitude as the
/// lists a shell is holding anyway; entries are overwritten, never duplicated.
#[derive(Debug, Default)]
pub struct TrackCache {
    tracks: Mutex<HashMap<TrackId, Track>>,
}

impl TrackCache {
    /// Remembers every track in `tracks` and hands the slice back, so a caller can
    /// write `self.cache.remember(tracks)` in the middle of a mapping chain.
    pub fn remember(&self, tracks: Vec<Track>) -> Vec<Track> {
        let mut held = self.lock();
        for track in &tracks {
            held.insert(track.id.clone(), track.clone());
        }
        tracks
    }

    pub fn get(&self, id: &TrackId) -> Option<Track> {
        self.lock().get(id).cloned()
    }

    /// `Mutex` poisoning is not a reason to fail: what is behind it is a plain map of
    /// catalog data, so a panic in another thread leaves it perfectly usable (the same
    /// reasoning as `app_core::FilterState` and `app_settings::SettingsHub`).
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<TrackId, Track>> {
        match self.tracks.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}
