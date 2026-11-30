# Decisions log (owner answers, 2026-11-29)

These supersede the open items in section 5 of `2026-11-29-master-plan.md`. Each entry says what was decided, what was
researched, and what it changes in the plan.

## D1. Remote control: Tailscale, not a VPS (phase 11a)

Decided: the desktop control API is reached over the owner's existing tailnet (Tailscale on phone, desktop and laptops). No VPS.

Why: the API stays on the desktop and is only reachable from devices already on the tailnet; Tailscale provides identity,
encryption and NAT traversal; there is no relay that sees playback state; no extra cost. A VPS would only be justified for access
from devices outside the tailnet, which the owner does not need.

Implementation: the API binds to the Tailscale interface address (or localhost), with a token file. Clients call it directly
over the tailnet. Later option: `tailscale-rs` (Rust, preview, tsnet-like) to put the app itself on the tailnet without the system
daemon. Start with the system daemon.

## D2. Offline audio caching: NOT PLANNED

Decided (owner, after the policy check): no audio caching in any release. Metadata and cover art may be cached locally, because
the TIDAL developer terms allow temporary caching of metadata and cover art.

Policy basis (TIDAL developer terms, developer.tidal.com): the terms forbid storing or compiling TIDAL content beyond what the
app strictly needs, locally hosting TIDAL content except temporary metadata and cover caching, and facilitating stream ripping.
Playback is only permitted through TIDAL's official unmodified Player module; Dunlin plays streams itself, which already sits
outside those terms and is the reason the desktop app stays unofficial. Offline audio would take that further and is not worth
the risk.

Changes: phase 7 and the mobile phases carry no audio download feature. Offline mode, where it exists, shows cached metadata and
covers only, and says so in the UI.

## D3. Framework: keep gpui-kit on desktop, Rust core plus Compose on Android

Decided: no new UI framework. Desktop stays on gpui-kit. Android is native Jetpack Compose over the shared Rust core.

Researched alternatives (GitHub, web search, 2026-11-29):
- Slint: Rust on iOS and Android, not JavaScript; a second toolkit, so it would mean rewriting the UI we have. Not chosen now.
- Blinc, Fission, FerroUI (0.5.0, Android emulator only), Xilem: young; mobile claims not proven. Not chosen.
- Dioxus, Tauri: webview based; excluded by the owner's no-JS constraint.
- Native Shell (longbridge/nsh): TSX/JS in its app model; excluded.
- gpui-mobile (Longbridge): experimental; kept as the spike option in section 3 of the master plan.

Reasoning: the value of the architecture is that business logic lives in the shared Rust core. If the core is clean, the UI can be
swapped later at small cost, so the UI choice does not need to be made now.

## D4. AI-generated tracks: a filter, with honest search

Decided: a setting "Allow AI-generated tracks", default OFF (owner answer, 2026-11-29 night: AI tracks do not play out of the box; he turns it on himself). Older settings files get OFF too. When OFF:
- AI-tagged tracks are not played in playlists, albums, radio, shuffle, autoplay or the queue suggestions, and are removed from
  Dunlin's own recommendations.
- Search still returns them, with the AI badge and a clear "AI tracks are off: turn on to play" message. Exact-title search always
  finds the track. This is deliberate: the owner has been recommended AI tracks and only found them by searching the exact title,
  so the filter must not hide them from search.
- Untagged AI tracks cannot be detected by the app; the report-to-TIDAL route is shown in the UI.

Basis: TIDAL's own toggle (July 2026) stops AI-labelled recordings playing and removes them from recommendations (TIDAL AI policy
and reviews); tagged tracks still show in some views and untagged ones slip through. Dunlin copies the working part and makes the
search behaviour explicit.

## D5. Local-file import: yes (phase 12)

Decided: local files can be imported into the library and play alongside TIDAL in one queue. The engine already decodes local
files; the work is a library model, file scanning (metadata via tags), and a separate source type in the queue.

## D6. Mobile distribution: sideload first

Decided: Android builds are sideloaded (signed APK) first. No Play Store listing until the owner decides. iOS is later (owner has
no iPhone).

## D7. Phase 7 scope and order

Decided: all of phase 7 (7a to 7k), ordered by ease. Order by the owner's choice: easiest first.

## D8. Translations

Decided: later. English only for now.

## D9. Phase 9/10 scope

Decided: Android (phase 9) with native Compose. iOS (phase 10) later.
