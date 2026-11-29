# Dunlin: feature gap analysis and roadmap to feature parity

Status: research, 2026-11-29. Sources are web search results and the public product pages/reviews cited inline; app behaviour
is from the repo as of `a6c8d79`. Nothing here is verified against a live TIDAL account (none on the research host).

## 1. What Dunlin has today (from the code)

- Playback: hi-res DASH and BTS streams, quality selection with auto fallback, gapless with prefetch, ReplayGain, seek,
  dB volume curve, MPRIS, media keys.
- Browse: search, album/artist/playlist/mix pages, My Collection (tracks, albums, artists, playlists, mixes), favorites,
  home carousels, track radio, credits.
- Queue: user queue separate from the playing context, "Next from <context>", shuffle, repeat, reorder, move, remove.
- Lyrics: time-synced with click-to-seek, plus the fullscreen Now Playing view with a Lyrics/Queue panel.
- Integrations: Last.fm and ListenBrainz scrobbling, Discord presence, history page.
- Presentation: two-row player bar, right-click track menu everywhere, AI badge, explicit badge, quality pill, themed
  scrollbars, virtualised long lists.

## 2. What the competition does that Dunlin does not (ranked by how much a daily user would miss it)

Ranking uses three questions: does it change how the app is used every day, is TIDAL's own app weak here (so a client can win),
and is it cheap enough to build now.

### Tier 1: daily-use gaps (build next)

1. **Sleep timer.** Free on Spotify and in most players (5 min to 1 h, or "end of track"). Trivial with our player state; big
   quality-of-life win for night listening. Spotify's version also fades out (see crossfade).
2. **Crossfade and smooth transitions, plus an explicit gapless switch.** Spotify has crossfade (0–12 s) and Automix. Plexamp has
   "sweet fades" and loudness leveling. Our gapless engine is in place: a crossfade mode is an extension of the prefetch state
   machine (overlap two decoders, equal-power ramp). Keep "off/gapless" as default.
3. **Smart shuffle that respects the playlist.** Spotify's Smart Shuffle (Premium) plays the playlist in random order and slips
   in tagged recommendations; TIDAL users complain that its shuffle is "unbelievably dumb" and repeats the same 3–4 suggestions at the
   end of a playlist (Reddit r/TIDAL, 2025–26). Dunlin can do better: a shuffle that never repeats a track within a session, can
   avoid two songs by the same artist back to back, and offers "shuffle, but keep album/artist runs" modes. This is a clear gap to
   beat TIDAL, not just match it.
4. **Playlist and queue sorting plus "Liked Songs" filters by genre/mood.** Spotify's redesigned queue, Smart Filters in the library
   and playlist sort controls (Sept 2025 Spotify newsroom). Dunlin has the library data; sorting and filtering are UI work.
5. **Sort and column choices on track lists** (title, artist, album, date added, duration, popularity). Users already sort TIDAL
   playlists by clicking headers to force a re-shuffle (Reddit); a proper sort menu is a daily win.
6. **Equalizer (10-band) with presets.** Plexamp has a 10-band EQ; Spotify has a basic equalizer; Feishin and Noctis have one.
   A tiny DSP stage in the engine plus a settings page. Needs careful test coverage (filters must not clip).
7. **Offline / downloads.** TIDAL has downloads on mobile; desktop is weaker. Dunlin cannot download DASH-protected content without
   TIDAL's offline entitlement, so this is a policy question first (see section 5): not for now.

### Tier 2: power-user and discovery (after Tier 1)

8. **Autoplay/radio that is playlist-aware.** TIDAL's radio is seeded from the last track only; Spotify's autoplay and TIDAL's
   own complaints show users want playlist-based radio. Dunlin can seed radio from the whole queue's genres/era (TIDAL's
   `mixes`/`radio` endpoints give the seed; the ranking is ours).
9. **Crossfade, Automix transitions, loudness leveling** (already partly there with ReplayGain: add a "leveling" mode for
   tracks without ReplayGain tags).
10. **Playback speed and pitch control**, rarely needed, but a Plexamp/Feishin/Spotify-podcast staple; cheap with a resampler.
11. **Collaborative/shared queues (Jam, Blend)**. Spotify's Jam and Blend are social. Dunlin can only do this with TIDAL's own
    sharing, which is limited. Park it; watch TIDAL's API.
12. **AI DJ / voice requests.** Spotify has a voiced AI DJ (Premium, selected markets). A text-prompt "make a playlist" needs an LLM
    backend. Possible later as an optional provider; not core.
13. **Sleep fade, visualiser, cast.** Visualiser and cast are already planned (phase 4). Keep them.
14. **Keyboard shortcuts and global media keys**: MPRIS is done; add a shortcut editor and a command palette (Ctrl+K) for power users.

### Tier 3: things TIDAL does well that Dunlin should match first

15. **Lossless and hi-res quality badges with real stream info**: done (quality pill). TIDAL's Max vs HiFi selection matches our
    auto fallback.
16. **Credits and track info**: done (credits page). Keep improving with ISRC/copyright lines.
17. **My Activity / year-in-review**: Dunlin has local play history; a "my activity" page (top artists per month) is in High Tide
    1.6 (Flathub, 2026) and is cheap from `app-history`. Good candidate.
18. **Block artists and tracks**: High Tide 1.6 added it; TIDAL has it on mobile. Needs a local filter in the catalog layer.
19. **Prefer clean versions** (High Tide 1.6): a local preference for explicit vs clean album versions. Cheap.
20. **Keep the computer awake while music plays**: High Tide 1.6; easy via a systemd/logind inhibitor on Linux.

## 3. Mobile: where TIDAL's app is weak and a companion could win

Findings from search: TIDAL's own mobile app is the common complaint target; the best mobile alternatives are Poweramp, Musicolet
(local only), Plexamp (own library, Android Auto/CarPlay, lossless, sonic similarity, loudness leveling, sweet fades) and Feishin
(self-hosted). A TIDAL mobile client that is not official would need to go through TIDAL's API like Dunlin does, which is the same
grey-area position (no Android/iOS client exists in the research), and there is no mature third-party mobile TIDAL client in
the search results. Things users praise in those apps and that TIDAL lacks or does poorly:

- Smart playlist and mix builders, sonically similar tracks, and queue control (Plexamp Plex Pass features).
- A real equalizer and loudness leveling.
- Gesture-driven mini-player and one-handed controls (rl-mobile, a Radiant Lyrics port for TIDAL Android, shows the demand:
  word-level and syllable-level lyrics, animated covers, crossfade, one-handed controls are all features that are community patches
  because TIDAL does not ship them).
- Local-first: sync with a local library and offline play with a separate queue (Musicolet's "play through an album then pick a
  random album" mode).
- Android Auto / CarPlay as first-class features.

### "Ecosystem" options (honest view)

- **Option A, desktop-first ecosystem (recommended first step):** keep Dunlin on desktop and add a small local HTTP/WebSocket
  control API (play/pause/queue/now playing) that a phone or watch can use over the LAN. High Tide already ships a local control API
  (prior-art note). A phone remote costs far less than a native mobile client and gives the "ecosystem" feel.
- **Option B, Pebble/watch and car:** rl-mobile shows a Pebble integration that reads lyrics and controls playback. Same control API.
- **Option C, native mobile client:** a Rust core crate (`tidal-api`, `app-core`, playback decoding) with Kotlin/Swift UI. Large
  scope; needs a mobile audio stack (ExoPlayer / AVPlayer) and background-audio work. Only after the desktop feature set is stable.
- **Option D, self-hosted bridge:** a server that caches TIDAL metadata and exposes it to Plexamp-like mobile apps (Subsonic API). Legal
  and token-custody questions; treat as research.

Recommendation: A now (cheap, builds on the existing `integrations` crate and MPRIS), B as a side effect, C later, D not.

## 4. Proposed roadmap (phases 7+)

- Phase 7a (1 week): sleep timer, track-list sorting, block artists/tracks, prefer clean versions, keep-awake inhibitor, activity page.
- Phase 7b (1–2 weeks): smart shuffle v2 (never repeat within a session, artist spacing, run modes), playlist-aware radio seed,
  crossfade (engine change, test with fake decoders), loudness leveling for untagged tracks.
- Phase 7c (1 week): 10-band equalizer and presets (engine DSP stage, settings page), playback speed.
- Phase 7d (1 week): command palette (Ctrl+K), keyboard shortcut editor, Subsonic-free local control API (JSON over localhost with
  a token file), a documented schema for future phone/watch clients.
- Later: Option C research spike (Kotlin/Swift + shared Rust core), cast and visualiser are already in phase 4.

## 5. Policy and grey-area notes (for the owner)

- Offline downloads: TIDAL's offline is entitlement-gated and DRM-protected; out of scope unless TIDAL's terms allow it. Do not
  build a download-to-file feature.
- Stream ripping, AI-generated detection and blocking, and the "hide AI tracks" setting: the owner decides whether Dunlin mirrors
  TIDAL's block toggle (open question from phase 6h).
- Mobile: no TIDAL-published API for mobile; Option C is the same grey zone as the desktop app. Treat as a separate decision.

## 6. Sources

- Reddit r/TIDAL, shuffle algorithm and autoplay threads (2025–26): TIDAL's radio is seeded from the last track; shuffle
  repeats suggestions; users describe the reorder/resort workaround.
- Moquz (Aug 2026), "15 Spotify features most users never use": Jam, Blend, daylist, Smart Shuffle, AI DJ, sleep timer,
  crossfade/Automix, private session, Connect, lyrics, equalizer.
- Spotify Newsroom, 25 ways in 2025 and "new user controls" (Sept 2025): redesigned queue, Smart Filters, smooth transitions,
  Lossless, DJ requests.
- Plex, Plexamp feature page: gapless, loudness leveling, sweet fades, precaching, sonic similarity, 10-band EQ, Android Auto/CarPlay.
- Flathub, High Tide 1.6.0 changelog (2026): block artists, playlist editing, My Activity, clean versions, keep-awake.
- GitHub meowarex/rl-mobile (2026): Android patches for TIDAL adding crossfade, word/syllable lyrics, one-handed controls, Waze and
  Pebble integrations. Third-party patching of the official app; not something Dunlin should copy.
- Android Central, Poweramp/Musicolet/Plexamp comparison; OpenAltFinder open-source alternatives (Feishin, Meelo, Noctis, Yuzic).
