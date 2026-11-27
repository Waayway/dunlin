# Prior art: existing TIDAL clients and what to take from them

Status: research notes, 2026-11-27. Read from shallow clones (code not copied). High Tide and Mare are
GPL-3.0, python-tidal (tidalapi) is LGPL-3.0: take ideas and protocol facts, never code.

## The apps

- **High Tide** (Nokse22/high-tide, Python + GTK4/libadwaita, GPL-3, ~690 stars, active, Flathub).
  The closest match to what we want. Pages: Explore, Activity, Collection, Album, Artist, Playlist, Mix,
  Search, Credits, Track list, generic carousel pages. Features: queue, time-synced lyrics, MPRIS,
  Discord RPC, Last.fm and ListenBrainz scrobbling, cast to Chromecast/DLNA, JACK/ALSA output, play-history
  reporting back to TIDAL, on-disk cache of played songs, secrets in libsecret keyring, QR login. Audio is
  GStreamer `playbin3` with `about-to-finish` for gapless and `rgvolume` for ReplayGain. DASH (.mpd)
  manifests are handed to GStreamer as a file or data URI; BTS manifests are a plain URL.
  Weak spots from its issues: UI freezes on skip/pause, pops between 96 kHz tracks. Its biggest files
  (player_object 2.2k lines, window 1.8k, utils 2.5k) are what AGENTS.md forbids: copy the feature list,
  not the structure.
- **Mare Player** (glima/mare-player, Rust + libcosmic + GStreamer + tidlers, GPL-3). The only Rust
  TIDAL client found, so the best reference for how Rust code splits the problem: `tidal/` (auth, client,
  player, play_reporter, play_history, mpris), `audio/spectrum`, `cache/` (turso SQLite for view state and
  images, songs on disk), `handlers/` (per-concern message handlers), `views/` (one file per screen),
  i18n via fluent. Extra features: track radio, activity feed, per-track detail, lyrics, spectrum
  visualiser, music video, update notice.
- **TIDAL Hi-Fi** (Mastermindzh/tidal-hifi, Electron around the web app + Widevine). Not a native client.
  Useful only for its integration list (MPRIS, ListenBrainz, Discord, local control API, hotkeys, theming).
- **python-tidal / tidalapi** (LGPL-3): the reference for endpoints and login flows that tidlers/tidalrs
  mirror.
- **Hummingbird** (gpui): the visual/architecture reference; local library only, so it has no remote
  catalog, login, or streaming layer. We add those.

## Facts that change the design

1. **Stream quality is decided by the OAuth client, not the subscription.** Mare measured it: device-code
   clients (TV / Automotive ids, including tidlers' default `4N3n6Q1x95LL5K7p`) are answered with
   LOSSLESS 16/44.1 even when HI_RES_LOSSLESS is asked for. Only the PKCE flow (the Android mobile
   client) gets hi-res FLAC and issues refresh tokens. So: login = PKCE in the user's browser by default;
   device-code is the fallback and caps at Lossless. HiRes is therefore a v1 decision about login flow,
   not a codec switch.
2. The client ids and secrets the open clients use are embedded in tidalapi/tidlers (base64 in
   tidalapi). That answers open decision 2 in the design doc: reusing a community client is the norm
   and the only route that streams. It stays a grey area under TIDAL's terms; keep the id configurable,
   say so in the README, ship no secrets of our own, and let the crate carry them.
3. **Fetching a stream does not count as a play.** Official apps post `playback_session` events to
   TIDAL's event producer; without them, plays do not show in Recently Played or recommendations and
   artists are not credited. Both High Tide and Mare implement a reporter. The event's `client` block
   must describe the same client the token belongs to. Rule (Mare): container listens (ALBUM/PLAYLIST/MIX/
   ARTIST) show in Recently Played, TRACK-only ones do not; report after the 50 percent mark.
4. Manifests come in two kinds: BTS (one URL, FLAC/AAC) and DASH MPD (hi-res FLAC in segments). The
   audio engine needs both: an HTTP range/streaming source for BTS and an MPD segment source for DASH
   (`tidalrs::playdash` exists; tidlers has DASH manifest parsing). Neither Hummingbird's engine nor
   symphonia does DASH by itself.
5. Many endpoints are country-scoped: after restoring a session, refresh the user info (country code)
   before catalog calls (tidlers note).
6. Cache split that works in Mare: SQLite for view state and images with LRU limit, songs on disk,
   videos never cached.
7. Gapless: High Tide needed a prefetch-next-track state machine (about-to-finish) plus failure
   handling; its bug list shows pops at sample-rate changes. Our engine owns this itself (resample or
   reopen the device on rate change) and should have tests for it.

## Library choice (Rust)

- `tidlers` 0.6.0 (crates.io, MIT, Codeberg upstream): PKCE + device flow, HiRes, DASH manifest parsing,
  session save/restore, `PlaybackReporter` and `EventClient` for play events, used by Mare. Preferred.
- `tidalrs` 0.6.2 (MIT, v1 API, device + PKCE, `playdash`, rodio feature): newer to the ecosystem (very
  few downloads) but a usable cross-check.
- `tidalv2` (v2 JSON:API from the OpenAPI spec): later, for catalog data TIDAL's v1 lacks.
- Keep all of them behind `tidal-api` so the choice is reversible.

## Feature list to copy (ranked)

Must (v1): login (PKCE + fallback), session persistence in keyring, search, album/artist/playlist/mix
pages, my collection + favorites, queue, gapless, quality selection, play reporting, MPRIS/media keys.
Should: time-synced lyrics, explore/home carousels, track radio, ReplayGain, image + metadata cache,
credits page, recently-played history.
Could (later): Last.fm/ListenBrainz scrobbling, Discord RPC, cast/DLNA, spectrum visualiser, music video,
share links, update notice.
