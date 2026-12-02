//! `TidalLibrary::favorite_tracks()` against a local server standing in for TIDAL's
//! favourites endpoint — the thing the owner actually hit ("it only fetches the first
//! 100 ... isn't all", then narrowed to "exactly 90, not 100"). Loopback only, no
//! account, no network beyond `127.0.0.1`.
//!
//! The shared pager (`tidal_api`'s own `paging::paginate`, private to that crate) is
//! exercised far more exhaustively, and more cheaply, by its own unit tests in
//! `crates/tidal-api/src/paging.rs`. This file instead proves the real wiring — HTTP
//! request, `tidlers`' typed deserialization, our mapping — end to end for one list.
//! `favorite_albums`/`favorite_tracks`'s sibling `playlists` share the identical pager
//! and are not re-proven end to end here; see the phase-14 report for why that call was
//! made. The album- and playlist-contents paging loops in `catalog.rs` (phase 15) share
//! the same pager and server harness and are proven end to end in their own files,
//! `tests/album_paging.rs` and `tests/playlist_paging.rs`.
//!
//! One test function, not six, same reason `device_login.rs` is one test: both
//! `tidlers::set_test_base_url` and (if a test ever needed it) `set_http_client` are
//! process-wide and first-call-wins, and `cargo test` runs every `#[test]` in a binary
//! as threads of one process, not one process each. The server's behaviour switches
//! between phases instead of between test functions.
//!
//! What this does **not** prove: an item that fails to deserialize mid-page does not
//! come back as "the rest of the page still loads" here, because `tidlers` deserializes
//! a whole page's `items` as one typed `Vec` — one bad item fails the whole page, and
//! that failure surfaces as the whole `favorite_tracks()` call returning `Err`, same as
//! it always did. The pager's own tolerance for an unmappable item (`try_map` returning
//! `None`) is real and unit-tested in `paging.rs`, but nothing between here and TIDAL's
//! real JSON can currently feed it a value that deserializes yet fails to map — every
//! mapping function in this crate is total. Flagged in the phase-14 report as a known
//! gap, not silently skipped.

mod support;

use std::sync::Arc;

use app_core::Library;
use support::paging_server::{PagingServer, Scenario, track_json};
use tidal_api::{ClientHandle, TidalLibrary};
use tidlers::auth::TidalAuth;
use tidlers::client::models::user::User;

/// A favourites entry wraps a track with the collection's own `created` date; the
/// endpoint never answers a metadata request first, so `PagingServer` never needs the
/// `metadata_json` fallback here.
fn favorite_item_json(id: u32) -> String {
    format!(
        r#"{{"created": "2026-01-01T00:00:00Z", "item": {}}}"#,
        track_json(id)
    )
}

/// A `TidalLibrary` with a user id already in hand (so `favorites` calls need no login),
/// pointed at `server` through `tidlers::set_test_base_url` — called exactly once for
/// this whole test binary, before the one test function that uses it.
fn library_against(server: &PagingServer) -> TidalLibrary {
    tidlers::set_test_base_url(server.base_url())
        .expect("the first (and only) prefix installed by this test binary");
    let mut client = tidlers::TidalClient::new(&TidalAuth::with_access_token(
        "not-a-real-access-token".to_string(),
    ));
    client.user_info = Some(User {
        user_id: 1,
        email: String::new(),
        country_code: "NL".to_string(),
        full_name: None,
        first_name: None,
        last_name: None,
        nickname: None,
        username: "dunlin-test-user".to_string(),
        address: None,
        city: None,
        postal_code: None,
        us_state: None,
        phone_number: None,
        birthday: 0,
        channel_id: 0,
        parent_id: 0,
        accepted_eula: true,
        created: 0,
        updated: 0,
        facebook_uid: None,
        apple_uid: None,
        google_uid: None,
        account_link_created: false,
        email_verified: true,
        new_user: false,
    });
    let handle = Arc::new(ClientHandle::new(
        client,
        Arc::new(app_store::MemoryStore::new()),
    ));
    TidalLibrary::new(handle)
}

#[tokio::test]
async fn favorite_tracks_loads_everything_against_every_paging_quirk_seen_in_practice() {
    let server = PagingServer::start(favorite_item_json, String::new(), None);
    let library = library_against(&server);

    // (a) TIDAL filters a 10th of every requested window out, same ratio as the
    // owner's own report (90 of 100), and `totalNumberOfItems` counts the hidden ones.
    server.set_scenario(Scenario::FilteredWindow {
        total: 250,
        hide_every: 10,
    });
    let tracks = library
        .favorite_tracks()
        .await
        .expect("a filtered window must not fail the load");
    let mut ids: Vec<u64> = tracks
        .iter()
        .map(|t| t.id.as_str().parse().unwrap())
        .collect();
    ids.sort_unstable();
    let no_dupes = ids.clone();
    ids.dedup();
    assert_eq!(ids, no_dupes, "no track id came back twice");
    assert_eq!(
        ids.len(),
        250 - 25,
        "every visible track, filtered ones excluded"
    );

    // (a) above the old 500-item cap.
    server.set_scenario(Scenario::FilteredWindow {
        total: 1200,
        hide_every: 10,
    });
    let tracks = library
        .favorite_tracks()
        .await
        .expect("a large filtered window");
    assert_eq!(tracks.len(), 1200 - 120);

    // (b) TIDAL clamps every page to 90 regardless of what was requested, no filtering
    // (so no overlap, and therefore no duplicates to de-duplicate away).
    server.set_scenario(Scenario::Clamped {
        total: 250,
        clamp: 90,
    });
    let tracks = library
        .favorite_tracks()
        .await
        .expect("a clamped page size");
    let mut ids: Vec<u64> = tracks
        .iter()
        .map(|t| t.id.as_str().parse().unwrap())
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, (0u64..250).collect::<Vec<_>>());

    // (b) above the old 500-item cap.
    server.set_scenario(Scenario::Clamped {
        total: 1200,
        clamp: 90,
    });
    let tracks = library
        .favorite_tracks()
        .await
        .expect("a large clamped list");
    let mut ids: Vec<u64> = tracks
        .iter()
        .map(|t| t.id.as_str().parse().unwrap())
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, (0u64..1200).collect::<Vec<_>>());

    // (d) a server that ignores `offset`: the pager must notice the repeat and stop,
    // not loop forever.
    server.set_scenario(Scenario::IgnoresOffset);
    let tracks = library
        .favorite_tracks()
        .await
        .expect("a server that ignores offset");
    let mut ids: Vec<u64> = tracks
        .iter()
        .map(|t| t.id.as_str().parse().unwrap())
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, (0u64..10).collect::<Vec<_>>());
    assert_eq!(
        server.offsets_seen().len(),
        2,
        "the repeat is caught on the second request, not retried forever"
    );

    // (e) nothing favourited at all.
    server.set_scenario(Scenario::Empty);
    let tracks = library
        .favorite_tracks()
        .await
        .expect("an empty list is not an error");
    assert!(tracks.is_empty());
    assert_eq!(
        server.offsets_seen().len(),
        1,
        "one request is enough to learn there is nothing"
    );
}
