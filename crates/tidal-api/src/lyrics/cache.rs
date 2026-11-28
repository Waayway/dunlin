use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use app_core::{Lyrics, TrackId};

/// Default number of tracks kept. Lyrics are a few kilobytes at most, and this is per
/// session (nothing is written to disk), so the bound is about not growing without end
/// over a long listening session rather than about saving memory.
const CAPACITY: usize = 64;

/// A bounded, per-session in-memory cache of lyrics lookups, so reopening the panel on a
/// track already looked at is instant and costs no request.
///
/// `None` (this track has no lyrics) is cached too — it is just as expensive to find out
/// a second time. Errors are never cached: a failed lookup should be retryable.
/// Eviction is insertion-order (oldest out first), which for a panel the user opens on
/// whatever is playing is the same thing as least-recently-used.
pub struct LyricsCache {
    inner: Mutex<Inner>,
    capacity: usize,
}

#[derive(Default)]
struct Inner {
    entries: HashMap<TrackId, Option<Lyrics>>,
    order: VecDeque<TrackId>,
}

impl Default for LyricsCache {
    fn default() -> Self {
        Self::with_capacity(CAPACITY)
    }
}

impl LyricsCache {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            inner: Mutex::new(Inner::default()),
            capacity: capacity.max(1),
        }
    }

    pub fn get(&self, id: &TrackId) -> Option<Option<Lyrics>> {
        self.lock().entries.get(id).cloned()
    }

    pub fn put(&self, id: TrackId, lyrics: Option<Lyrics>) {
        let mut inner = self.lock();
        if inner.entries.insert(id.clone(), lyrics).is_none() {
            inner.order.push_back(id);
        }
        while inner.order.len() > self.capacity {
            if let Some(oldest) = inner.order.pop_front() {
                inner.entries.remove(&oldest);
            }
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::LyricLine;
    use std::time::Duration;

    fn lyrics(text: &str) -> Lyrics {
        Lyrics {
            lines: vec![LyricLine::synced(Duration::ZERO, text)],
            synced: true,
            provider: None,
        }
    }

    #[test]
    fn a_miss_and_a_hit_are_distinguishable_from_a_cached_none() {
        let cache = LyricsCache::default();
        assert_eq!(cache.get(&TrackId::new("t1")), None);

        cache.put(TrackId::new("t1"), None);
        assert_eq!(cache.get(&TrackId::new("t1")), Some(None));

        cache.put(TrackId::new("t2"), Some(lyrics("hello")));
        assert_eq!(cache.get(&TrackId::new("t2")), Some(Some(lyrics("hello"))));
    }

    #[test]
    fn the_oldest_entry_is_evicted_once_the_bound_is_reached() {
        let cache = LyricsCache::with_capacity(2);
        cache.put(TrackId::new("t1"), Some(lyrics("one")));
        cache.put(TrackId::new("t2"), Some(lyrics("two")));
        cache.put(TrackId::new("t3"), Some(lyrics("three")));

        assert_eq!(cache.get(&TrackId::new("t1")), None);
        assert!(cache.get(&TrackId::new("t2")).is_some());
        assert!(cache.get(&TrackId::new("t3")).is_some());
    }

    #[test]
    fn re_putting_a_track_replaces_it_without_growing_the_order() {
        let cache = LyricsCache::with_capacity(2);
        cache.put(TrackId::new("t1"), Some(lyrics("one")));
        cache.put(TrackId::new("t1"), Some(lyrics("one again")));
        cache.put(TrackId::new("t2"), Some(lyrics("two")));

        // Only two distinct tracks were ever inserted, so neither is evicted.
        assert_eq!(
            cache.get(&TrackId::new("t1")),
            Some(Some(lyrics("one again")))
        );
        assert!(cache.get(&TrackId::new("t2")).is_some());
    }

    #[test]
    fn a_zero_capacity_still_keeps_one_entry_rather_than_dividing_by_zero() {
        let cache = LyricsCache::with_capacity(0);
        cache.put(TrackId::new("t1"), Some(lyrics("one")));
        assert!(cache.get(&TrackId::new("t1")).is_some());
    }
}
