# TIDAL client library notes

Status: research spike, 2026-11-27. Read from `~/.cargo/registry/src/.../tidlers-0.6.0` and
`tidalrs-0.6.2` after `cargo build` in a throwaway crate (`$TMPDIR/tidal-phase1a/spike`, deleted
after this job). No secrets below: ids/secrets stay inside the library, never copied here.

## Pick: `tidlers` 0.6.0 (crates.io, MIT)

Builds clean from crates.io on the first try (`cargo build`, ~36s cold). It is also what Mare
Player (the only other Rust TIDAL client, prior art) uses, has a purpose-built
`PlaybackReporter`/`EventClient` for play-event reporting, and covers every catalog area we need.
Cross-checked `tidalrs` 0.6.2 as the brief's fallback: it also builds clean (~26s cold) and is a
usable alternative (own DASH crate `playdash`, `stream-download`), but its API is thinner (no
built-in event reporter) and it has far fewer downloads/less real-world use. Going with `tidlers`;
the choice stays reversible because nothing outside `tidal-api` will name its types.

### (a) PKCE login end to end

`TidalAuth::with_pkce()` configures a `PkceConfig` (code verifier/challenge, the embedded Android
client id/secret, `client_unique_key`) via `PkceConfig::try_default()` — the id/secret are
base64-encoded constants baked into the crate (`auth/credentials.rs`), decoded at runtime; we
never see or store them ourselves.

1. `client.initiate_pkce_login()` builds `https://login.tidal.com/authorize?...` (constant
   `PKCE_AUTH_URL`) with `response_type=code`, the challenge, `appMode=android`, etc. Open this in
   the system browser.
2. The user logs in on tidal.com. TIDAL redirects the browser to `redirect_uri`, which defaults to
   **`https://tidal.com/android/login/auth?code=...`** (`PKCE_URI_REDIRECT`, a page on TIDAL's own
   domain, not something we control) — confirmed in *both* `tidlers` and `tidalrs` (the latter's
   own test asserts the identical default). This is a PKCE client registered as a mobile app with
   TIDAL; there is no reason to expect TIDAL's auth server accepts an arbitrary
   `http://127.0.0.1:<port>/...` redirect_uri for it, and we cannot verify on this host (no network,
   no account). **So: no loopback listener by default** — the viable mechanism is "paste the
   redirected URL" (the browser ends up on a TIDAL page carrying `?code=...` in its address bar;
   the user copies that URL back into the app).
3. `client.finish_pkce_login(&redirect_url)` parses the `code` query param and exchanges it at
   `POST https://auth.tidal.com/v1/oauth2/token` (`OAUTH2_V1_LOCATION`), applying the resulting
   access/refresh tokens to `session.auth` and filling `user_info`.

This matches the design doc's decision: PKCE (the Android client) is the only flow that returns a
refresh token *and* unlocks HiRes.

### (b) Device-code flow

`TidalAuth::with_oauth()` + `client.get_oauth_link()` → `POST
https://auth.tidal.com/v1/oauth2/device_authorization`, returning `device_code`, `user_code`,
`verification_uri`, `verification_uri_complete` (link with the code pre-filled), `expires_in`,
`interval`. `client.wait_for_oauth(device_code, expires_in, interval, status_tx)` then polls
`POST .../token` every `interval` seconds; TIDAL's "keep waiting" signal is an HTTP 400 with body
`{"error":"authorization_pending",...}` — the library recovers that body from its own
`RequestClientError::StatusCode` (a 4xx is turned into a hard error at the transport layer first)
rather than treating 400 as fatal. An optional `mpsc::UnboundedSender<OAuthStatus>` reports
`Waiting`/`Error`/`Success` back to the caller, which is exactly the shape `AwaitingDeviceCode`
needs. Per the design doc, this flow is capped at Lossless by TIDAL server-side (OAuth client
decides the ceiling, not something the library controls).

### (c) Token refresh and session save/restore

`client.refresh_access_token(force: bool)` refreshes via `POST .../token` with
`grant_type=refresh_token`, using the PKCE client id/secret if `pkce_login` was used or the
device-flow ones otherwise (the library picks the right pair itself); returns `Ok(true)` if it
refreshed, `Ok(false)` if the token was still valid and `force` was false. `TidalAuth` tracks
`refresh_expiry` + `last_refresh_time` so a caller can decide when to call it.

Session save/restore is `TidalClient::get_json()` / `TidalClient::from_json(&str)`: serializes
(and restores) `user_info: Option<User>` and the whole `session: TidalSession` (locale, time
offset, audio/video quality, playback mode, and nested `auth: TidalAuth` — client id/secret in use,
access token, refresh token, refresh expiry, last refresh time, user id, the three login-mode
flags, and the full `pkce_config`). **That whole JSON blob is a secret** (it carries the live
access + refresh token in plain text) — `app-store` must treat whatever `get_json()` returns as an
opaque ciphertext-grade blob, never log it, and `tidal-api` is the only place that calls
`get_json`/`from_json`.

### (d) Can base URLs be overridden for a local mock server?

**Updated, phase 14 — yes, now.** At the time this was written there was no such seam. Since
then the vendored `vendor/tidlers` copy (kept verbatim otherwise, see `VENDOR.md`) gained a
`test-base-urls` Cargo feature exposing `tidlers::set_test_base_url`/`set_http_client`
(`tidal-api/tests/support`, `device_login.rs`, `injected_client.rs`): a dev-dependency-only,
process-wide, first-call-wins seam that redirects every base URL's *origin* to a local server
while keeping the path, so a loopback TLS server can stand in for TIDAL in a test. The original
claim below ("no wiremock/local-server integration test... without patching the crate") no longer
holds for anything built after that feature landed; it is left for the history.

Every endpoint method still hardcodes one of the five base-URL constants in `urls.rs`
(`API_V1_LOCATION`, `API_V2_LOCATION`, `OPEN_API_V2_LOCATION`, `WEB_API_V2_LOCATION`,
`OAUTH2_V1_LOCATION`, `EVENTS_LOCATION`) via `ApiRequestBuilder::with_base_url(...)`, and that
builder (and its `with_base_url`) is `pub(crate)` — not reachable from outside the crate. There is
no constructor or setting that redirects `tidlers` at a caller-supplied base URL from outside the
crate; the `test-base-urls` feature above is the one seam, and it is dev-dependency-only on
purpose (`tidal-api/Cargo.toml`'s comment on that line explains why a normal build never sees it).

### (e) Quality / stream manifests: BTS vs DASH

`TrackPlaybackInfoResponse` (`client/models/track/playback.rs`) carries `manifest_mime_type` +
base64 `manifest` and exposes `manifest_parsed: Option<ParsedTrackManifest>`, an enum of:
- `Json(JsonTrackManifest)` — BTS: a flat list of plain URLs, used for Low/High/Lossless.
- `Dash(DashManifest)` — the HiRes tiers: DASH MPD describing an init segment plus a
  `$Number$`-templated media segment URL (`get_init_url()` / `get_segment_url(n)` helpers already
  parse the template). Matches prior-art finding #4 (BTS = one URL, DASH = segmented, hi-res-only).

### (f) Catalog calls available

`client/api/`: `home.rs` (home/explore shelves), `search.rs`, `album.rs`, `artist.rs`,
`track.rs`, `mix.rs`, `playlist.rs` (via `collection/playlist.rs`), `collection/{album,artist,
favorites,folder,playlist,save_for_later,track}.rs` (my collection + favorites CRUD),
`activity.rs` (activity feed), `feed.rs`, `video.rs`, `subscription.rs`, `user.rs`. Everything the
design doc's v1 "Must"/"Should" list needs is present.

### (g) Play-event reporter API

`client.report_playback_session(&PlaybackSession, &EventClient)` posts one `playback_session`
event (group `play_log`, version 2) to `POST https://ec.tidal.com/api/event-batch` as an AWS SQS
`SendMessageBatch`-shaped form body; `user`/`client` identity in the payload comes from decoding
the access token's own JWT claims (`uid`/`cid`/`sid`), not from anything we pass in, so the
reported client always matches the token that earned it (prior-art finding #3's rule). A
`PlaybackReporter::spawn(EventClient)` worker queues listens on an unbounded channel and reports
them off the playback path. `PlaybackSession` carries `source_type`/`source_id` so we can follow
the "container listens show in Recently Played, track-only ones do not, report past 50%" rule from
the design doc — that 50%-mark policy is ours to implement in the audio-engine phase, the library
only transports the event.

### (h) Async runtime and TLS backend

`tidlers`'s own `Cargo.toml` depends on `tokio` with only `rt` + `sync` features (no
`rt-multi-thread`, no `macros` outside dev-deps) — it expects to run on a Tokio runtime the host
app provides, it does not spin up its own. `reqwest = "0.13"` with features `["json","form"]`
only; the build pulled in `rustls`, `tokio-rustls`, `rustls-platform-verifier`, `hyper-rustls` and
*no* OpenSSL/native-tls crate at all, so the TLS backend is rustls (good for cross-platform
packaging, no system OpenSSL dependency). Fits gpui as: **one Tokio runtime (`rt-multi-thread`) on
a background thread, created once at startup; gpui's own executor never touches it.** UI-side
async work (login polling, catalog calls) goes to that thread via `tokio::spawn`, results come
back to gpui through a channel awaited inside `cx.spawn`/`cx.background_spawn`, so the UI thread
is never blocked and gpui's executor never has to understand Tokio reactors. Documented again as a
doc comment in `tidal-app` per the Step 4 brief.

### (i) Paging limits and quirks seen in practice (phase 14)

Three things observed about `offset`/`limit` paging on the favourites and playlists endpoints
(`get_collection_track_favorites`, `get_collection_album_favorites`, `list_playlists_page`), from
the owner's own TIDAL account (see `reports/phase-14.md` for the fix and tests):

- **Favourite artists refuse a limit above 50.** `get_collection_artists` (cursor-paged, not
  offset-paged) answers a `limit` over 50 with `HTTP 400 {"description":"getArtistsInFolder.limit:
  must be less than or equal to 50", ...}`. `tidal-api` requests 50 there and nowhere else; do not
  raise it.
- **A page can come back shorter than the limit requested, without that meaning the list ended.**
  The owner requested 100 favourite tracks and got back 90 on the first page. We cannot tell from
  the response alone whether that is TIDAL filtering unavailable items out of the requested window
  (next page should start at `offset + limit`) or TIDAL silently clamping the page size (next page
  should start right after what was actually returned). `tidal-api`'s pager
  (`crates/tidal-api/src/paging.rs`) assumes neither: it always advances by what was *received* and
  de-duplicates by id across pages, which is correct either way at the cost of re-fetching (and
  discarding) a few already-seen items in the "filtered window" case.
- **`totalNumberOfItems` can count items a page never shows.** Treat it as an upper bound for when
  to stop paging (with headroom — the pager stops once `offset` has passed `total` by more than one
  page), never as an exact count to match against what came back.

### (j) The same paging bug, in the catalog endpoints too (phase 15)

Phase 14 fixed the *list of playlists* (`list_playlists_page`) and favourites, but flagged
`crates/tidal-api/src/catalog.rs` as sharing the identical `page_len < PAGE_SIZE || len >=
PAGE_CAP` loop for a playlist's own *contents*, an album's tracklist, an artist's albums, and an
artist's top tracks. Phase 15 routed all four through the same `paging::paginate` helper (see
`reports/phase-15.md`).

- **Verified, by reading the vendored `tidlers` source, not assumed:** `get_album_items`,
  `get_artist_albums`, `get_artist_tracks` and `get_playlist_items_with_etag` (`client/api/
  album.rs`, `artist.rs`, `collection/playlist.rs`) each check `limit > 100` and return
  `TidalError::InvalidArgument` *before sending the request* if it is. 100 is therefore a
  known-good ceiling for all four, same as favourites/albums/playlists already used; none of them
  has been seen (in source or otherwise) to refuse 100 the way favourite artists refuses anything
  over 50. `tidal-api`'s `PAGE_SIZE` for all four stays at 100.
- **Assumed, not verified against a real account:** that TIDAL's actual runtime behaviour at these
  endpoints matches favourites' two quirks above (a short page not meaning the end, `total`
  counting hidden items). The agent host that made this fix has no TIDAL account and no network;
  the local-server tests in `tests/album_paging.rs` and `tests/playlist_paging.rs` prove the pager
  handles both known explanations correctly, not that either explanation is what TIDAL actually
  does for these four endpoints specifically.
- **A playlist's `numberOfTracks` header can now be checked against what was actually loaded.**
  `TidalCatalog::playlist()` compares the two after paging finishes and `tracing::warn!`s with both
  numbers (plus how many entries were knowingly skipped, e.g. videos) when they differ by more than
  that known-skip count — so a `RUST_LOG=tidal_api=warn` run against the real account will show
  whether TIDAL hides playlist tracks the same way it hides favourites.
- `get_artist_albums`/`get_artist_tracks` share the identical pager but are only unit-tested via
  `paging.rs`'s own tests, not end to end with a local server — `playlist`/`album` were the
  owner-visible cases the brief asked for; see `reports/phase-15.md` for that call.

## What is NOT covered by this spike

- Never called any TIDAL endpoint for real (no network, no account on this host) — everything
  above is read from source, not observed live.
- `tidalrs` was only skimmed (its `auth.rs`, enough to confirm the same fixed Android redirect URI)
  — not built against our real usage, not used.
- DASH segment fetching/parsing at the audio-engine layer (phase 2) is out of scope here; this note
  only establishes that the manifest *types* exist and what shape they are.
