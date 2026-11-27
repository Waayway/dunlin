# TIDAL desktop client in gpui: design

Status: draft v0, 2026-11-27. Owner: Waayway.

## Goal

A fast, native, good-looking desktop player for TIDAL, in the style of Hummingbird (gpui,
sidebar + content + bottom transport bar), where the library is the user's TIDAL account instead of
local files. Linux first (the dev host), Windows and macOS stay possible because gpui and the audio
stack are cross-platform.

## Non-goals (v1)

Downloads/offline, music videos, Dolby Atmos, scrobbling, Discord RPC, an extension system, a mobile
app. Local-file playback (Hummingbird already does it).

## Findings that shape the design

- Hummingbird depends on the crates.io packages `gpui-unofficial` and
  `gpui-platform-gpui-unofficial` (1.28), not on a git rev of zed. Try this route first.
- Hummingbird audio: symphonia decode, cpal output, rubato resampling, rtrb ring buffer, ReplayGain.
  Same building blocks fit TIDAL's FLAC/AAC streams.
- TIDAL has no public API that returns full-length streams to third parties. All community clients use
  the same unofficial v1 API with an OAuth client id (device-code or PKCE login). Rust options:
  `tidalrs` (MIT, crates.io, v1 API, device + PKCE, DASH helper `playdash`, optional rodio) and
  `tidlers` (Codeberg, HiRes needs PKCE). `tidalv2` covers the official v2 JSON:API (catalog and
  user data, track manifests). Not affiliated with TIDAL; use is at the account owner's own risk and
  must respect TIDAL's terms. Say so in the README.
- A COSMIC-only TIDAL app exists (Mare Player, libcosmic + GStreamer). No gpui one that we know of.

## Architecture

Cargo workspace, one crate per concern:

- `tidal-app` (bin): wiring, config, startup.
- `app-ui`: gpui views and components (shell, sidebar, pages, player bar, theme tokens). Depends only
  on service traits.
- `app-core`: domain types (Track, Album, Artist, Playlist, Quality), service traits
  (`Catalog`, `Library`, `Session`, `Player`), app state/models. No gpui, no network.
- `tidal-api`: the only crate that talks to TIDAL. Wraps `tidalrs`/`tidlers` behind the core traits;
  device-code login, token refresh, search, albums, artists, playlists, favorites, playback info.
- `audio-engine`: stream a URL/DASH manifest, decode (symphonia), resample, output (cpal), gapless
  queue, volume, seek, ReplayGain. Pure Rust, testable with local files and a fake source.
- `app-store`: SQLite (sqlx or rusqlite) cache for metadata and images, settings; session tokens in the
  OS keyring (fallback: 0600 file).
- `app-fakes`: in-memory fake Catalog/Library/Player used by UI tests and the headless screenshots.

## Screens (v1)

Login (device-code: show link + code), Home (mixes, recently played), Search, Album, Artist,
Playlist, My Collection (tracks, albums, artists, playlists), Queue, Settings (quality, output
device). Bottom bar: art, title/artist, transport, seek, volume, quality badge. MPRIS/media keys on
Linux.

## Phases

0. Scaffold: workspace, gpui window with the Hummingbird-like shell on fake data, theme tokens,
   headless screenshot, CI-style checks. Proves the gpui dependency route.
1. Auth + catalog: `tidal-api` login (device flow), session persistence, search/album/artist/playlist
   pages on real data (needs a user to log in, verified by the owner).
2. Playback: audio-engine, queue, transport bar, quality selection, gapless.
3. Library, favorites, playlists edit, media keys/MPRIS, packaging (Nix package, AppImage).

## Open decisions (owner)

1. Final name (and GitHub home: personal vs vanWaaijProductions, private vs public).
2. Which OAuth client id to ship with: one registered at developer.tidal.com (limited, may not stream
   full tracks) vs the community device-flow ids the other open clients use (works, but a grey area
   under TIDAL's terms). The code reads it from config so either works.
3. Quality default (Lossless vs HiRes) and whether HiRes (DASH, PKCE) is in v1.
