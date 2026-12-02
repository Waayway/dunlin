//! A reusable offset pager for TIDAL's favourites and playlists endpoints.
//!
//! A page can come back shorter than the limit requested for two different reasons we
//! cannot tell apart from the response alone: TIDAL filtered unavailable items out of
//! the requested window (the next page should start after the *window*, i.e. at
//! `offset + limit`), or TIDAL silently clamped the page size (the next page should
//! start right after what was actually *returned*). [`paginate`] handles both the same
//! way: it always advances by what was received, and de-duplicates by id across pages —
//! the "filtered window" case then re-sees a few items at the next offset, the "clamped"
//! case never overlaps, and either way nothing already seen comes back twice.

use std::collections::HashSet;
use std::future::Future;
use std::hash::Hash;

use app_core::CoreError;

/// Above this many unique items, a list stops growing even if TIDAL reports more to
/// come: nothing downstream usefully shows more than this, and it is a backstop against
/// a server that never reports an end.
pub const SAFETY_CEILING: usize = 10_000;

/// One page of raw (not yet mapped) items, as returned by a TIDAL list endpoint.
pub struct Page<Raw> {
    pub items: Vec<Raw>,
    /// The endpoint's own total count, when the response carries one. TIDAL's
    /// `totalNumberOfItems` has been seen to count items filtered out of every page, so
    /// it is an upper bound on how far to page, not a count to match exactly.
    pub total: Option<u32>,
}

/// What [`paginate`] collected.
pub struct Paged<Mapped> {
    pub items: Vec<Mapped>,
    /// How many raw items `try_map` turned into `None` — already logged per item as it
    /// happened, handed back here too because a caller that expects some of its own
    /// (e.g. a playlist's videos, real items TIDAL counts separately from
    /// `numberOfTracks`) needs it to tell an explained gap from the server having
    /// silently hidden items it should not have.
    pub skipped: u32,
}

/// Fetches every page of a TIDAL list and maps each item, tolerating what has been seen
/// in practice: a short page that is not the end of the list, a `total` that counts
/// hidden items, and a server that repeats a page instead of honouring `offset`.
///
/// `fetch_page` is called with `(limit, offset)`, `limit` always `page_size`. `key_of`
/// extracts a stable identity from a raw item, used only to de-duplicate across pages
/// and to detect a repeated page — never to decide whether to keep or map an item.
/// `try_map` converts a raw item, returning `None` for one that cannot be used; such an
/// item is logged and counted, not treated as a reason to abort the rest of the list.
pub async fn paginate<Raw, Mapped, Key, Fetch, Fut>(
    list_kind: &str,
    page_size: u32,
    mut fetch_page: Fetch,
    mut key_of: impl FnMut(&Raw) -> Key,
    mut try_map: impl FnMut(Raw) -> Option<Mapped>,
) -> Result<Paged<Mapped>, CoreError>
where
    Fetch: FnMut(u32, u32) -> Fut,
    Fut: Future<Output = Result<Page<Raw>, CoreError>>,
    Key: Eq + Hash,
{
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    let mut offset = 0u32;
    let mut pages = 0u32;
    let mut skipped = 0u32;
    let mut total_reported: Option<u32> = None;
    let mut previous_first_key: Option<Key> = None;

    loop {
        let page = fetch_page(page_size, offset).await?;
        pages += 1;
        let page_len = page.items.len();
        tracing::debug!(list_kind, offset, page_len, "paging: page fetched");

        if page.items.is_empty() {
            break;
        }

        let first_key = key_of(&page.items[0]);
        if previous_first_key.as_ref() == Some(&first_key) {
            tracing::warn!(
                list_kind,
                offset,
                "paging: the server repeated the previous page instead of honouring offset; stopping"
            );
            break;
        }
        previous_first_key = Some(first_key);

        let mut new_unseen = 0usize;
        for raw in page.items {
            let key = key_of(&raw);
            if !seen.insert(key) {
                continue;
            }
            new_unseen += 1;
            match try_map(raw) {
                Some(mapped) => items.push(mapped),
                None => {
                    skipped += 1;
                    tracing::warn!(
                        list_kind,
                        offset,
                        "paging: an item could not be mapped; skipping it"
                    );
                }
            }
        }

        offset += page_len as u32;
        if let Some(total) = page.total {
            total_reported = Some(total);
        }

        if new_unseen == 0 {
            // Reaching the end looks like this too: with a filtered window the pages
            // overlap, and the last one holds nothing new once `offset` has walked up
            // to the reported total. That is the normal end of the list, not a problem;
            // stopping *before* the total is the case worth a warning.
            if total_reported.is_some_and(|total| offset >= total) {
                tracing::debug!(list_kind, offset, "paging: reached the end of the list");
            } else {
                tracing::warn!(
                    list_kind,
                    offset,
                    "paging: a page had no new items before the end; stopping"
                );
            }
            break;
        }
        if items.len() >= SAFETY_CEILING {
            tracing::warn!(
                list_kind,
                count = items.len(),
                "paging: hit the safety ceiling; the list was cut"
            );
            break;
        }
        if let Some(total) = total_reported
            && offset > total.saturating_add(page_size)
        {
            break;
        }
    }

    tracing::info!(
        list_kind,
        requested = page_size,
        received = items.len(),
        total_reported,
        pages,
        skipped,
        "paging: list loaded"
    );
    Ok(Paged { items, skipped })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// A raw item: an id plus whether it should fail to map.
    #[derive(Clone, Copy)]
    struct Raw {
        id: u32,
        mappable: bool,
    }

    fn key_of(raw: &Raw) -> u32 {
        raw.id
    }

    fn try_map(raw: Raw) -> Option<u32> {
        raw.mappable.then_some(raw.id)
    }

    /// A fake collection: `total` items, `page_size` requested each time, each page
    /// windowed starting at `offset` over `visible_every` (every Nth item hidden, 0 to
    /// hide nothing — the "TIDAL filtered the window" case), or clamped to at most
    /// `clamp` items per response regardless of what was requested (the "TIDAL clamped
    /// the page" case, `visible_every = 0`).
    struct FakeCollection {
        total: u32,
        visible_every: u32,
        clamp: Option<usize>,
        requests: Mutex<Vec<u32>>,
    }

    impl FakeCollection {
        fn windowed(total: u32, visible_every: u32) -> Self {
            Self {
                total,
                visible_every,
                clamp: None,
                requests: Mutex::new(Vec::new()),
            }
        }

        fn clamped(total: u32, clamp: usize) -> Self {
            Self {
                total,
                visible_every: 0,
                clamp: Some(clamp),
                requests: Mutex::new(Vec::new()),
            }
        }

        async fn fetch(&self, limit: u32, offset: u32) -> Result<Page<Raw>, CoreError> {
            self.requests.lock().unwrap().push(offset);
            let window_end = (offset + limit).min(self.total);
            let mut items: Vec<Raw> = (offset..window_end)
                .filter(|position| {
                    self.visible_every == 0 || (position + 1) % self.visible_every != 0
                })
                .map(|position| Raw {
                    id: position,
                    mappable: true,
                })
                .collect();
            if let Some(clamp) = self.clamp {
                items.truncate(clamp);
            }
            Ok(Page {
                items,
                total: Some(self.total),
            })
        }
    }

    fn block_on<F: Future>(future: F) -> F::Output {
        pollster::block_on(future)
    }

    #[test]
    fn a_filtered_window_still_returns_every_visible_item_with_no_duplicates() {
        // Every 10th underlying item is hidden: a 100-item request window comes back
        // with 90 visible items ("case a" from the owner's 90-not-100 report).
        let server = FakeCollection::windowed(250, 10);
        let items = block_on(paginate(
            "test",
            100,
            |limit, offset| server.fetch(limit, offset),
            key_of,
            try_map,
        ))
        .unwrap()
        .items;
        let mut ids: Vec<u32> = items.clone();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), items.len(), "no id came back twice");
        let total_underlying = 250u32;
        let hidden = total_underlying / 10;
        assert_eq!(items.len() as u32, total_underlying - hidden);
    }

    #[test]
    fn a_filtered_window_above_the_old_cap_still_returns_everything() {
        let server = FakeCollection::windowed(1200, 10);
        let items = block_on(paginate(
            "test",
            100,
            |limit, offset| server.fetch(limit, offset),
            key_of,
            try_map,
        ))
        .unwrap()
        .items;
        assert_eq!(items.len(), 1200 - 1200 / 10);
    }

    #[test]
    fn a_clamped_page_size_still_returns_every_item_for_250() {
        // The server always answers with at most 90 items, no matter the requested
        // limit, starting exactly at the requested offset ("case b").
        let server = FakeCollection::clamped(250, 90);
        let items = block_on(paginate(
            "test",
            100,
            |limit, offset| server.fetch(limit, offset),
            key_of,
            try_map,
        ))
        .unwrap()
        .items;
        let mut sorted = items.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..250).collect::<Vec<_>>());
    }

    #[test]
    fn a_clamped_page_size_still_returns_every_item_above_the_old_cap() {
        let server = FakeCollection::clamped(1200, 90);
        let items = block_on(paginate(
            "test",
            100,
            |limit, offset| server.fetch(limit, offset),
            key_of,
            try_map,
        ))
        .unwrap()
        .items;
        let mut sorted = items.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..1200).collect::<Vec<_>>());
    }

    #[test]
    fn an_empty_list_returns_empty_after_one_request() {
        let server = FakeCollection::windowed(0, 0);
        let items = block_on(paginate(
            "test",
            100,
            |limit, offset| server.fetch(limit, offset),
            key_of,
            try_map,
        ))
        .unwrap()
        .items;
        assert!(items.is_empty());
        assert_eq!(server.requests.lock().unwrap().len(), 1);
    }

    #[test]
    fn an_unmappable_item_in_the_middle_is_skipped_and_the_rest_come_back() {
        async fn fetch(_limit: u32, offset: u32) -> Result<Page<Raw>, CoreError> {
            if offset > 0 {
                return Ok(Page {
                    items: Vec::new(),
                    total: Some(5),
                });
            }
            let items = (0..5)
                .map(|id| Raw {
                    id,
                    mappable: id != 2,
                })
                .collect();
            Ok(Page {
                items,
                total: Some(5),
            })
        }
        let paged = block_on(paginate("test", 100, fetch, key_of, try_map)).unwrap();
        assert_eq!(paged.items, vec![0, 1, 3, 4]);
        assert_eq!(paged.skipped, 1, "the one unmappable item is counted");
    }

    #[test]
    fn a_server_that_ignores_offset_stops_after_the_first_page_with_no_infinite_loop() {
        async fn fetch(_limit: u32, _offset: u32) -> Result<Page<Raw>, CoreError> {
            let items = (0..10).map(|id| Raw { id, mappable: true }).collect();
            Ok(Page {
                items,
                total: Some(1000),
            })
        }
        let items = block_on(paginate("test", 10, fetch, key_of, try_map))
            .unwrap()
            .items;
        assert_eq!(items, (0..10).collect::<Vec<_>>());
    }

    #[test]
    fn a_server_with_no_total_at_all_still_terminates_on_an_empty_page() {
        struct NoTotal;
        impl NoTotal {
            async fn fetch(&self, limit: u32, offset: u32) -> Result<Page<Raw>, CoreError> {
                let total = 30u32;
                let window_end = (offset + limit).min(total);
                let items = (offset..window_end)
                    .map(|id| Raw { id, mappable: true })
                    .collect();
                Ok(Page { items, total: None })
            }
        }
        let server = NoTotal;
        let items = block_on(paginate(
            "test",
            10,
            |limit, offset| server.fetch(limit, offset),
            key_of,
            try_map,
        ))
        .unwrap()
        .items;
        assert_eq!(items, (0..30).collect::<Vec<_>>());
    }

    #[test]
    fn the_safety_ceiling_cuts_a_list_that_never_ends() {
        async fn fetch(limit: u32, offset: u32) -> Result<Page<Raw>, CoreError> {
            let items = (offset..offset + limit)
                .map(|id| Raw { id, mappable: true })
                .collect();
            Ok(Page { items, total: None })
        }
        let items = block_on(paginate("test", 100, fetch, key_of, try_map))
            .unwrap()
            .items;
        assert_eq!(items.len(), SAFETY_CEILING);
    }
}
