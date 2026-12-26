//! `TidalCatalog::playlist()`'s track-items loop against the same TIDAL paging quirks
//! `favorites_paging.rs` proved for `favorite_tracks` — the owner-visible case named in
//! the phase-15 brief: a playlist with more than ~90 tracks came back short because
//! `catalog.rs`'s `get_playlist_items` loop shared favourites' pre-phase-14 bug
//! (`page_len < PAGE_SIZE || len >= PAGE_CAP`). Fixed by routing it through the same
//! shared `paging::paginate` helper. Loopback only, no account, no network beyond
//! `127.0.0.1`.
//!
//! One test function, not several, same reason as `favorites_paging.rs`:
//! `tidlers::set_test_base_url` is process-wide and first-call-wins.

mod support;

use std::sync::Arc;

use app_core::{Catalog, PlaylistId};
use support::paging_server::{PagingServer, Scenario, track_json};
use tidal_api::{ClientHandle, TidalCatalog};
use tidlers::auth::TidalAuth;
use tidlers::client::models::user::User;

const PLAYLIST_UUID: &str = "11111111-2222-3333-4444-555555555555";

/// `get_playlist`'s one-shot response, fetched once before `get_playlist_items` starts
/// paging. `creator.id` matches the test user's own id below so
/// `ClientHandle::resolve_creator_name` takes its no-network shortcut instead of
/// expecting a `get_user_v1` request this server does not answer.
fn playlist_metadata_json() -> String {
    format!(
        r#"{{
            "uuid": "{PLAYLIST_UUID}",
            "title": "Long Playlist",
            "numberOfTracks": 1,
            "numberOfVideos": 0,
            "creator": {{"id": 1}},
            "description": "",
            "duration": 1234,
            "lastUpdated": "2026-01-01T00:00:00.000+0000",
            "created": "2025-01-01T00:00:00.000+0000",
            "type": "USER",
            "publicPlaylist": false,
            "url": "https://tidal.com/playlist/{PLAYLIST_UUID}",
            "image": "cover-uuid",
            "popularity": 0,
            "squareImage": "square-uuid",
            "customImageUrl": null,
            "promotedArtists": [],
            "lastItemAddedAt": null
        }}"#
    )
}

/// A playlist item entry wraps a track tagged `"type": "track"`; `get_playlist_items`
/// requires an `ETag` response header (set on every response via `PagingServer::start`,
/// since metadata requests do not mind the extra header either).
fn playlist_item_json(id: u32) -> String {
    format!(
        r#"{{"item": {}, "type": "track", "cut": null}}"#,
        track_json(id)
    )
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
async fn playlist_items_load_everything_against_every_paging_quirk_seen_in_practice() {
    let server = PagingServer::start(
        playlist_item_json,
        playlist_metadata_json(),
        Some(("etag", "\"test-etag\"".to_string())),
    );
    let catalog = catalog_against(&server);

    // A playlist of 105 tracks (the brief's own owner-visible example, generalised to
    // above the old 500-item cap too): TIDAL filters a 10th of every requested window
    // out, `totalNumberOfItems` counting the hidden ones.
    server.set_scenario(Scenario::FilteredWindow {
        total: 1200,
        hide_every: 10,
    });
    let detail = catalog
        .playlist(PlaylistId::new(PLAYLIST_UUID))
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
    assert_eq!(
        detail.playlist.track_ids.len(),
        ids.len(),
        "the playlist's own track_ids match what came back, not the stale header count"
    );

    // TIDAL clamps every page to 90 regardless of what was requested, above the old cap.
    server.set_scenario(Scenario::Clamped {
        total: 1200,
        clamp: 90,
    });
    let detail = catalog
        .playlist(PlaylistId::new(PLAYLIST_UUID))
        .await
        .expect("a clamped page size");
    let mut ids: Vec<u64> = detail
        .tracks
        .iter()
        .map(|t| t.id.as_str().parse().unwrap())
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, (0u64..1200).collect::<Vec<_>>());
    for track in &detail.tracks {
        let id: u64 = track.id.as_str().parse().unwrap();
        assert_eq!(
            track.meta.playlist_position,
            Some(id),
            "no gaps in this scenario, so the fetch position matches the id TIDAL gave it"
        );
    }

    // A server that ignores `offset`: the pager must notice the repeat and stop.
    server.set_scenario(Scenario::IgnoresOffset);
    let detail = catalog
        .playlist(PlaylistId::new(PLAYLIST_UUID))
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

    // An empty playlist must not error.
    server.set_scenario(Scenario::Empty);
    let detail = catalog
        .playlist(PlaylistId::new(PLAYLIST_UUID))
        .await
        .expect("an empty list is not an error");
    assert!(detail.tracks.is_empty());
    assert_eq!(
        server.offsets_seen().len(),
        1,
        "one request is enough to learn there is nothing"
    );
}
