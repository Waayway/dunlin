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

## D10. Equalizer: graphic/parametric, not ten fixed bands (phase 11)

Decided (owner, verbatim): "i dont want 10 bands i want a graphic eq. meaning points to move around and the 3 properties of
1. freq, 2. db +/- 3. Q (the size of the area around it) and the ability to switch to shelf or lowpass or high pass".

Changes: the phase 7g ten-band equalizer (fixed ISO centres, one shared Q, peaking filters only) is replaced before its one
release: `app_core::ParametricEq` holds 1-12 freely placed points, each with its own kind (peak, low shelf, high shelf, low-pass,
high-pass), frequency, gain, Q and enabled flag; a pre-amp applies before the bands. The settings page draws them on a
log-frequency/dB graph with draggable handles instead of ten -/+ rows. See `docs/equalizer.md` for the model, ranges and the
settings-file migration (v12's ten gains become ten peak points at the same centres/Q, so an upgraded install sounds identical).
Android UI for the equalizer is out of scope for phase 11 (the shared model is ready for it); per-device/per-track profiles and
importing AutoEQ/Wavelet files are follow-ups, not decided against.

## D11. Equalizer headroom: opt-in, backed by a limiter (phase 13)

Owner report (verbatim): "it works perfectly, only it gets quieter when i push eq up."

Cause: the automatic headroom turned the whole signal down by the curve's own peak boost plus a margin, unconditionally, so
boosting any band also turned everything else down to make room for it.

Decided: the automatic headroom becomes `EqualizerSettings::auto_headroom`, off by default (and for every settings file from
before this field existed) — see `docs/equalizer.md`'s "Headroom and the limiter" section for the engine side. Off, a boosted
band keeps its own gain; a new lookahead peak limiter (`audio_engine::equalizer::Limiter`, ceiling −0.3 dBFS) catches whatever
that lets through, so a full-scale track boosted past 0 dBFS is still transparent rather than clipped. On, the engine
reproduces the exact pre-phase-13 behaviour. One toggle, "Automatic headroom", sits under the pre-amp row in the settings
page; the pre-amp's own clip hint reads one of two ways depending on the flag (see the same doc section for the exact
wording). Settings file bumped to v14, purely additive.

## D12. Equalizer: a profile per output (phase 16)

Owner report (verbatim): "also build the android eq screen. and link the eq to an output. because i want to eq the car
but not my headphones the same way."

Decided: `Settings::equalizer` stays the one default profile every install already has; an output that needs its own curve
gets an entry in a new `Settings::output_equalizers: BTreeMap<OutputKey, OutputEq>` (settings v15, purely additive — an
older file's map is empty and every output keeps playing the default exactly as it did). `app_core::active_equalizer`
resolves which one is actually playing (that output's own profile if it has one, else the default); the desktop settings
page gets an "Editing: Default | This output" selector plus a toggle to split a profile off or drop it, instead of always
editing `settings.equalizer` directly. See `docs/equalizer.md`'s "A profile per output" section for the model, the engine's
`EngineEvent::OutputChanged`, how the live curve is applied with no sink reopen, the desktop UI and the shared
`dunlin-core`/`dunlin-ffi` surface.

Split from the owner's request: this phase is the "link the eq to an output" half plus the shared API; the Android EQ
screen itself is a later worker's job, built on the FFI surface (`dunlin-core::Core`'s equalizer methods, restated in
`dunlin-ffi`) and the minimal `Backend`/`FakeBackend`/`RustBackend` additions this phase leaves in `apps/android/`.

Deviations from the brief, stated so a later worker does not have to re-derive them: removing an output's own profile
("use the default EQ for \<output\>") is immediate, with no confirmation dialog — the same one-click removal the block
lists already use; the cap (`app_core::MAX_OUTPUT_PROFILES`, 32) evicts by creation order, not true last-use, since
tracking real recency would mean writing to the map on every playback resolve rather than only when a profile is
created, edited or removed.
