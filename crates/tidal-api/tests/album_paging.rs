//! `TidalCatalog::album()`'s track-items loop against the same TIDAL paging quirks
//! `favorites_paging.rs` proved for `favorite_tracks` — the phase-14 report flagged
//! `catalog.rs`'s `get_album_items` loop as sharing the identical
//! `page_len < PAGE_SIZE || len >= PAGE_CAP` bug (an album with more than ~90 tracks
//! would come back short), fixed in phase 15 by routing it through the same shared
//! `paging::paginate` helper favourites already used. Loopback only, no account, no
//! network beyond `127.0.0.1`.
//!
//! `get_artist_albums`/`get_artist_tracks` (also fixed in phase 15) share the identical
//! pager and are not re-proven end to end here or in their own file — see the phase-15
//! report for why that call was made; they are covered by `paging.rs`'s own unit tests.
//!
//! One test function, not several, same reason as `favorites_paging.rs`:
//! `tidlers::set_test_base_url` is process-wide and first-call-wins.

mod support;

use std::sync::Arc;

use app_core::{AlbumId, Catalog};
use support::paging_server::{PagingServer, Scenario, track_json};
use tidal_api::{ClientHandle, TidalCatalog};
use tidlers::auth::TidalAuth;
use tidlers::client::models::user::User;

/// `get_album`'s one-shot response, fetched once before `get_album_items` starts
/// paging. Only `numberOfTracks` is asserted on elsewhere in this file; everything
/// else is a minimal valid value (`mapping::album`'s own tests already cover content).
fn album_metadata_json() -> String {
    r#"{
        "id": 1, "title": "Test Album", "duration": 1758,
        "streamReady": true, "payToStream": false, "adSupportedStreamReady": true,
        "djReady": true, "stemReady": false, "streamStartDate": "2010-01-01T00:00:00.000+0000",
        "allowStreaming": true, "premiumStreamingOnly": false,
        "numberOfTracks": 1, "numberOfVideos": 0, "numberOfVolumes": 1,
        "releaseDate": "2006-07-04", "copyright": "c", "type": "ALBUM",
        "version": null, "url": "https://tidal.com/album/1", "cover": "abc-def",
        "vibrantColor": null, "videoCover": null, "explicit": false, "upc": "1",
        "popularity": 1, "audioQuality": "LOSSLESS", "audioModes": ["STEREO"],
        "upload": false,
        "artist": {"id": 1, "name": "Test Artist", "handle": null, "picture": null},
        "artists": [{"id": 1, "name": "Test Artist", "handle": null, "picture": null}]
    }"#
    .to_string()
}

/// An album items entry wraps a track with the item's own `type`; no ETag needed
/// (`get_album_items` uses a plain `send()`, unlike `get_playlist_items`).
fn album_item_json(id: u32) -> String {
    format!(r#"{{"item": {}, "type": "ALBUM"}}"#, track_json(id))
}

fn catalog_against(server: &PagingServer) -> TidalCatalog {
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
    TidalCatalog::new(handle)
}

#[tokio::test]
async fn album_items_load_everything_against_every_paging_quirk_seen_in_practice() {
    let server = PagingServer::start(album_item_json, album_metadata_json(), None);
    let catalog = catalog_against(&server);

    // The owner's own report, generalised: a 10th of every requested window filtered
    // out, `totalNumberOfItems` counting the hidden ones too — and above the old
    // 500-item cap, which an album with a long deluxe tracklist could exceed.
    server.set_scenario(Scenario::FilteredWindow {
        total: 1200,
        hide_every: 10,
    });
    let detail = catalog
        .album(AlbumId::new("1"))
        .await
        .expect("a filtered window must not fail the load");
    let mut ids: Vec<u64> = detail
        .tracks
        .iter()
        .map(|t| t.id.as_str().parse().unwrap())
        .collect();
    ids.sort_unstable();
    let no_dupes = ids.clone();
    ids.dedup();
    assert_eq!(ids, no_dupes, "no track id came back twice");
    assert_eq!(
        ids.len(),
        1200 - 120,
        "every visible track, filtered ones excluded"
    );

    // TIDAL clamps every page to 90 regardless of what was requested, above the old cap.
    server.set_scenario(Scenario::Clamped {
        total: 1200,
        clamp: 90,
    });
    let detail = catalog
        .album(AlbumId::new("1"))
        .await
        .expect("a clamped page size");
    let mut ids: Vec<u64> = detail
        .tracks
        .iter()
        .map(|t| t.id.as_str().parse().unwrap())
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, (0u64..1200).collect::<Vec<_>>());

    // A server that ignores `offset`: the pager must notice the repeat and stop.
    server.set_scenario(Scenario::IgnoresOffset);
    let detail = catalog
        .album(AlbumId::new("1"))
        .await
        .expect("a server that ignores offset");
    let mut ids: Vec<u64> = detail
        .tracks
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

    // An album with no items at all (not realistic, but must not error).
    server.set_scenario(Scenario::Empty);
    let detail = catalog
        .album(AlbumId::new("1"))
        .await
        .expect("an empty list is not an error");
    assert!(detail.tracks.is_empty());
    assert_eq!(
        server.offsets_seen().len(),
        1,
        "one request is enough to learn there is nothing"
    );
}
