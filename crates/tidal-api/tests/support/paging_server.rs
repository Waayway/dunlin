//! A generic loopback server standing in for any TIDAL offset/limit list endpoint.
//! Every one of them answers `{"limit":...,"offset":...,"totalNumberOfItems":...,
//! "items":[...]}` (confirmed by reading `tidlers`' response models for favourites,
//! album items, artist albums/top-tracks and playlist items), so one server can stand
//! in for any of them — only the per-item JSON shape and, for a flow that fetches a
//! playlist's or album's own metadata first, a fixed metadata body, differ per test.
//!
//! Lifted out of `favorites_paging.rs`, which proved this pattern first against
//! `favorite_tracks`, so the album- and playlist-contents paging tests do not
//! re-derive the same socket/request-parsing plumbing. `#![allow(dead_code)]` for the
//! same reason `mod.rs`'s does: each test binary that includes this module uses only
//! part of it.
#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// How the server should answer the next paginated request(s), set per phase of the
/// one test function in each file that uses this.
#[derive(Clone, Copy)]
pub enum Scenario {
    /// TIDAL filtered unavailable items out of each requested window: every
    /// `hide_every`th underlying item (1-indexed) is missing from a page, and `total`
    /// counts the hidden ones too — the owner's own "90, not 100" report, generalised.
    FilteredWindow { total: u32, hide_every: u32 },
    /// TIDAL never returns more than `clamp` items per response, from the requested
    /// offset exactly, regardless of the limit asked for.
    Clamped { total: u32, clamp: usize },
    /// Always answers with the same first ten items, whatever `offset` was requested.
    IgnoresOffset,
    /// Nothing in the list at all.
    Empty,
}

#[derive(Default)]
struct Shared {
    scenario: Option<Scenario>,
    offsets_seen: Vec<u32>,
}

/// A loopback HTTP server standing in for one TIDAL offset/limit list endpoint, plus
/// (if the flow being tested fetches one first) the one-shot metadata request ahead of
/// it. Plain HTTP, one request/response per connection — nothing here needs TLS, and a
/// server that only ever answers once cannot hide a pipelining bug behind a connection
/// reqwest decided to reuse.
pub struct PagingServer {
    port: u16,
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl PagingServer {
    /// `item_json(id)` renders one fully-wrapped item for a paginated request (a
    /// request whose query string carries `limit=`, which every list endpoint's
    /// `with_pagination` adds and no one-shot metadata endpoint ever does). Any other
    /// request gets `metadata_json` verbatim — enough for a flow that fetches an
    /// album's or playlist's own metadata once before it starts paging; pass an empty
    /// string when the flow under test never makes such a request (favourites).
    /// `extra_header`, when set, is added to every response: `get_playlist_items`
    /// requires an `ETag` response header or `tidlers` rejects the response outright,
    /// so the playlist test sets one here; album items need none, so that test leaves
    /// it `None`.
    pub fn start(
        item_json: fn(u32) -> String,
        metadata_json: String,
        extra_header: Option<(&'static str, String)>,
    ) -> Self {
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
                        let _ = serve_one(
                            &mut stream,
                            &shared,
                            item_json,
                            &metadata_json,
                            extra_header.as_ref(),
                        );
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

    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// Switches the server to `scenario` and clears what it has observed so far, so
    /// each phase of the one test function using this starts from a clean slate.
    pub fn set_scenario(&self, scenario: Scenario) {
        let mut shared = self.lock();
        shared.scenario = Some(scenario);
        shared.offsets_seen.clear();
    }

    /// The `offset` of every paginated request seen since the last `set_scenario`, in
    /// order — not counting the one-shot metadata request a flow may have made first.
    pub fn offsets_seen(&self) -> Vec<u32> {
        self.lock().offsets_seen.clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Shared> {
        match self.shared.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

impl Drop for PagingServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(("127.0.0.1", self.port));
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

fn serve_one(
    stream: &mut TcpStream,
    shared: &Arc<Mutex<Shared>>,
    item_json: fn(u32) -> String,
    metadata_json: &str,
    extra_header: Option<&(&'static str, String)>,
) -> std::io::Result<()> {
    let request_line = read_request_line(stream)?;
    let body = if request_line.contains("limit=") {
        let (limit, offset) = parse_pagination(&request_line);
        let mut shared = match shared.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        shared.offsets_seen.push(offset);
        let scenario = shared
            .scenario
            .expect("a scenario was set before any paginated request landed");
        items_page_json(scenario, limit, offset, item_json)
    } else {
        metadata_json.to_string()
    };

    let extra_header = extra_header
        .map(|(name, value)| format!("{name}: {value}\r\n"))
        .unwrap_or_default();
    stream.write_all(
        format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n{extra_header}connection: close\r\n\r\n{}",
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
/// `tidal-api` always sends explicitly, so the defaults are never actually exercised —
/// just a safe fallback over a malformed line.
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

fn items_page_json(
    scenario: Scenario,
    limit: u32,
    offset: u32,
    item_json: fn(u32) -> String,
) -> String {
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

    let items: Vec<String> = ids.iter().map(|id| item_json(*id)).collect();
    format!(
        r#"{{"limit": {limit}, "offset": {offset}, "totalNumberOfItems": {total}, "items": [{}]}}"#,
        items.join(",")
    )
}

/// A minimal but valid `tidlers::client::models::track::Track`, varying only by id —
/// enough to prove the real deserialize-and-map path, not a content check (that is
/// `mapping::track`'s own job, already tested there). Shared by every list endpoint
/// whose items embed a track.
pub fn track_json(id: u32) -> String {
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
