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
//! made.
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

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use app_core::Library;
use tidal_api::{ClientHandle, TidalLibrary};
use tidlers::auth::TidalAuth;
use tidlers::client::models::user::User;

/// How the server should answer the next request(s), set per phase of the one test
/// function below.
#[derive(Clone, Copy)]
enum Scenario {
    /// TIDAL filtered unavailable items out of each requested window: every
    /// `hide_every`th underlying item (1-indexed) is missing from a page, and `total`
    /// counts the hidden ones too — the owner's own "90, not 100" report, generalised.
    FilteredWindow { total: u32, hide_every: u32 },
    /// TIDAL never returns more than `clamp` items per response, from the requested
    /// offset exactly, regardless of the limit asked for.
    Clamped { total: u32, clamp: usize },
    /// Always answers with the same first ten items, whatever `offset` was requested.
    IgnoresOffset,
    /// No favourites at all.
    Empty,
}

#[derive(Default)]
struct Shared {
    scenario: Option<Scenario>,
    offsets_seen: Vec<u32>,
}

/// A loopback HTTP server in TIDAL's favourites endpoint's place. Plain HTTP: nothing
/// here depends on TLS, and `tidlers`' default `reqwest::Client` talks it natively.
struct FavoritesServer {
    port: u16,
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl FavoritesServer {
    fn start() -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("an ephemeral loopback port");
        let port = listener.local_addr().expect("the bound address").port();
        let shared: Arc<Mutex<Shared>> = Arc::new(Mutex::new(Shared::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let join = std::thread::spawn({
            let shared = Arc::clone(&shared);
            let stop = Arc::clone(&stop);
            move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::SeqCst) {
                        return;
                    }
                    if let Ok(mut stream) = stream {
                        let _ = serve_one(&mut stream, &shared);
                    }
                }
            }
        });
        Self {
            port,
            shared,
            stop,
            join: Some(join),
        }
    }

    fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// Switches the server to `scenario` and clears what it has observed so far, so
    /// each phase of the one test function below starts from a clean slate.
    fn set_scenario(&self, scenario: Scenario) {
        let mut shared = self.lock();
        shared.scenario = Some(scenario);
        shared.offsets_seen.clear();
    }

    fn offsets_seen(&self) -> Vec<u32> {
        self.lock().offsets_seen.clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Shared> {
        match self.shared.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

impl Drop for FavoritesServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(("127.0.0.1", self.port));
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

/// One request, one response, then the connection closes — same reasoning as
/// `tests/support`'s `AuthServer`: a server that only ever answers once cannot hide a
/// pipelining bug behind a connection reqwest decided to reuse.
fn serve_one(stream: &mut TcpStream, shared: &Arc<Mutex<Shared>>) -> std::io::Result<()> {
    let request_line = read_request_line(stream)?;
    let (limit, offset) = parse_pagination(&request_line);

    let body = {
        let mut shared = match shared.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        shared.offsets_seen.push(offset);
        let scenario = shared
            .scenario
            .expect("a scenario was set before any request landed");
        favorites_page_json(scenario, limit, offset)
    };

    stream.write_all(
        format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
            body.len(),
            body
        )
        .as_bytes(),
    )?;
    stream.flush()
}

/// Just the request line (`GET /path?query HTTP/1.1`) plus draining the rest of the
/// headers up to the blank line — a GET has no body, so nothing after that matters.
fn read_request_line(stream: &mut TcpStream) -> std::io::Result<String> {
    let mut raw: Vec<u8> = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        if stream.read(&mut byte)? == 0 {
            break;
        }
        raw.push(byte[0]);
        if raw.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    let text = String::from_utf8_lossy(&raw);
    Ok(text.lines().next().unwrap_or_default().to_string())
}

/// `limit`/`offset` out of a request line's query string. Defaults match what
/// `TidalLibrary::favorite_tracks` always sends explicitly, so the defaults are never
/// actually exercised — just a safe fallback over a malformed line.
fn parse_pagination(request_line: &str) -> (u32, u32) {
    let query = request_line
        .split_whitespace()
        .nth(1)
        .and_then(|path| path.split_once('?'))
        .map(|(_, query)| query)
        .unwrap_or_default();
    let params: HashMap<&str, &str> = query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .collect();
    let limit = params
        .get("limit")
        .and_then(|v| v.parse().ok())
        .unwrap_or(100);
    let offset = params
        .get("offset")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    (limit, offset)
}

fn favorites_page_json(scenario: Scenario, limit: u32, offset: u32) -> String {
    let (ids, total): (Vec<u32>, u32) = match scenario {
        Scenario::FilteredWindow { total, hide_every } => {
            let window_end = (offset + limit).min(total);
            let ids = (offset..window_end)
                .filter(|position| (position + 1) % hide_every != 0)
                .collect();
            (ids, total)
        }
        Scenario::Clamped { total, clamp } => {
            let window_end = (offset + limit).min(total);
            let mut ids: Vec<u32> = (offset..window_end).collect();
            ids.truncate(clamp);
            (ids, total)
        }
        Scenario::IgnoresOffset => ((0..10).collect(), 1000),
        Scenario::Empty => (Vec::new(), 0),
    };

    let items: Vec<String> = ids
        .iter()
        .map(|id| {
            format!(
                r#"{{"created": "2026-01-01T00:00:00Z", "item": {}}}"#,
                track_json(*id)
            )
        })
        .collect();
    format!(
        r#"{{"limit": {limit}, "offset": {offset}, "totalNumberOfItems": {total}, "items": [{}]}}"#,
        items.join(",")
    )
}

/// A minimal but valid `tidlers::client::models::track::Track`, varying only by id —
/// enough to prove the real deserialize-and-map path, not a content check (that is
/// `mapping::track`'s own job, already tested there).
fn track_json(id: u32) -> String {
    format!(
        r#"{{
            "id": {id}, "title": "Track {id}", "duration": 100, "replayGain": 0.0, "peak": 0.0,
            "allowStreaming": true, "streamReady": true, "payToStream": false,
            "adSupportedStreamReady": true, "djReady": false, "stemReady": false,
            "streamStartDate": null, "premiumStreamingOnly": false, "trackNumber": 1,
            "volumeNumber": 1, "version": null, "popularity": 0, "copyright": null,
            "bpm": null, "key": null, "keyScale": null,
            "url": "http://www.tidal.com/track/{id}", "isrc": null, "editable": false,
            "explicit": false, "audioQuality": "LOW", "audioModes": ["STEREO"],
            "mediaMetadata": null, "upload": false, "accessType": "PUBLIC",
            "spotlighted": false, "dateAdded": null, "index": null,
            "artist": {{"id": 1, "name": "Test Artist", "handle": null, "picture": null}},
            "artists": [{{"id": 1, "name": "Test Artist", "handle": null, "picture": null}}],
            "album": null, "mixes": null, "itemUuid": null
        }}"#
    )
}

/// A `TidalLibrary` with a user id already in hand (so `favorites` calls need no login),
/// pointed at `server` through `tidlers::set_test_base_url` — called exactly once for
/// this whole test binary, before the one test function that uses it.
fn library_against(server: &FavoritesServer) -> TidalLibrary {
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
    let server = FavoritesServer::start();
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
