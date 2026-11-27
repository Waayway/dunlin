# TIDAL desktop client in gpui: design

Status: draft v1, 2026-11-27. Owner: Waayway. Supersedes v0. Prior art and findings:
`docs/research/prior-art.md`.

## Goal

A fast, native, good-looking desktop player for TIDAL in the style of Hummingbird (gpui, sidebar +
content + bottom transport bar) whose library is the user's TIDAL account, with feature parity to the
best open clients (High Tide, Mare): hi-res playback, lyrics, scrobbling, Discord presence, casting,
visualiser, music video, MPRIS. Linux first (dev host); Windows and macOS stay possible because gpui and
the audio stack are cross-platform.

## Decisions (owner, 2026-11-27)

- Hi-res (HI_RES_LOSSLESS) is in v1. Login is PKCE in the user's browser by default; device-code is a
  fallback capped at Lossless (the OAuth client decides the stream ceiling).
- Everything in the prior-art "Could" list is in scope: scrobbling (Last.fm, ListenBrainz), Discord RPC,
  cast/DLNA, spectrum visualiser, music video, share links, update notice. They land in the last phase,
  each behind a small trait and a settings toggle, so a hard one cannot block a release.
- Reusing the community OAuth clients embedded in tidlers is accepted (it is the only route that
  streams); the id stays configurable, no secrets of ours are shipped, the README states it is
  unofficial, not affiliated, and a grey area under TIDAL's terms.

## Non-goals

Downloads/offline files, Dolby Atmos, a mobile app, an extension system, local-file playback.

## Architecture

Cargo workspace, one crate per concern, many small files (AGENTS.md rules):

- `tidal-app` (bin): wiring, config, startup, CLI flags.
- `app-core`: domain types (Track, Album, Artist, Playlist, Mix, Lyrics, Quality, ids), service traits
  (`Catalog`, `Library`, `Session`, `Player`, `PlayReporter`, `Scrobbler`, `Presence`, `CastTarget`),
  app state/models. No gpui, no network.
- `app-ui`: gpui views and components, theme tokens. Depends only on `app-core` traits.
- `tidal-api`: the only crate that talks to TIDAL; wraps `tidlers` (fallback `tidalrs`) behind core
  traits: PKCE + device login, token refresh, catalog, collection, playlists CRUD, mixes/radio, lyrics,
  credits, playback info (BTS + DASH manifests), play-event reporting (50 percent rule, container
  source types), country-scoped calls after session restore.
- `audio-engine`: sources (HTTP stream for BTS, DASH segment source for MPD), symphonia decode, rubato
  resample, cpal output with device selection, gapless queue with prefetch, rate-change handling without
  pops, ReplayGain, volume, seek, FFT tap for the visualiser. Tests with local files and a fake source.
- `app-store`: SQLite (metadata/view cache, play history, settings), image cache with LRU limit, songs
  cache on disk, session in the OS keyring (fallback 0600 file).
- `integrations`: scrobbling (Last.fm, ListenBrainz), Discord RPC, MPRIS, cast (Chromecast, DLNA), share
  links, update check; one module per integration.
- `media-video`: music video (HLS H.264/AAC) decode and render into a gpui surface. Highest risk: start
  with a spike that proves a frame path into gpui before committing to a design.
- `app-fakes`: in-memory fakes of every trait for UI tests and headless screenshots.

## Screens

Login (browser PKCE, device-code fallback with link + code), Home/Explore (carousels), Activity feed,
Search, Album, Artist, Playlist, Mix/Radio, Track detail + Credits, My Collection (tracks, albums,
artists, playlists, mixes), Queue, Lyrics (time-synced), History, Settings (quality, output device,
cache, integrations, update check), video theatre. Bottom bar: art, title/artist, transport, seek,
volume, quality badge, visualiser, cast button.

## Phases

0. Scaffold + gpui shell on fakes + headless screenshots. (running)
1. `tidal-api` + auth + `app-store`: PKCE/device login, keyring session, catalog pages on real data
   (needs the owner to log in once; everything else tested on recorded/fake HTTP).
2. `audio-engine` + play reporting: BTS and DASH, gapless, ReplayGain, quality selection, MPRIS basic.
3. Collection and playlists (favorites, create/edit), queue, radio, lyrics, credits, history, cache.
4. Integrations: Last.fm, ListenBrainz, Discord RPC, cast (Chromecast + DLNA), visualiser, share links,
   update check.
5. Music video (spike first), packaging (Nix package, AppImage, Windows/macOS builds).

## Verification limits on the agent host

No GPU, no display, no TIDAL account, no speakers, no cast devices. Proven here: unit/integration tests
on fakes and recorded HTTP, headless gpui screenshots (software Vulkan), decoding and DASH assembly of
fixture audio to a null sink. Needs the owner's machine: real login and streaming, hi-res output
quality, Windows/macOS, cast devices, Discord, MPRIS clients, music video.
