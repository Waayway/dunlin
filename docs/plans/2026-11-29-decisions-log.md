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

## D13. The Android equalizer, and how Android decides which output is playing (phase 18)

The second half of D12's split: the Compose equalizer screen, on the `dunlin-core`/`dunlin-ffi` surface D12 left behind.
Settings → Equalizer, plus a Tune button in Now Playing's control row. See `apps/android/README.md`'s "The equalizer, and
a curve per output" and `docs/equalizer.md`'s "The Android screen (phase 18)".

Decided, and worth writing down because none of it is derivable from the desktop:

- **Kotlin owns "which output is playing", and the media service owns the watching.** Only the platform can say "A2DP to
  VW Discover Media", so `Backend.setActiveOutput` stays a hint from Kotlin to Rust. The `AudioManager` device callback is
  registered by `playback/PlaybackService.kt` (`playback/ActiveOutputs.kt`), *not* by the screen: the case the owner asked
  for is a phone in a pocket with the screen off and no activity alive, and a callback owned by a screen would be gone by
  then. The screen reads the answer back out of `audio/ActiveOutputState.kt`, an app-scoped holder, because the FFI
  `PlayerSnapshot` carries no `current_output` field back the other way.
- **The priority, when several outputs are connected.** The playing `AudioTrack`'s own routed device
  (`AudioTrack.getRoutedDevice`, published by `audio/AndroidPcmOutput.kt` through `audio/RoutedOutput.kt`) wins outright
  whenever there is one — it is not a guess, it is where the samples are going. Otherwise:
  `TYPE_BUS` (Android Automotive: the phone *is* the head unit) > Bluetooth A2DP/LE and USB audio/headset/accessory >
  wired headset/headphones/line > built-in speaker > anything else. Bluetooth and USB share a rank because **a car over
  Android Auto is one of those two** — Android Auto is a projection protocol, not an audio route, so there is no "car" to
  detect separately and the device's own name ("VW Discover Media") is what the owner will recognise. Ties inside a rank
  go to the platform's own device order.
- **Keys**: `bluetooth:<name>` / `usb:<name>` / `wired` / `speaker` / `car`, and the bare `bluetooth` / `usb` when there
  is no usable name. Never an address or a handle, so a profile survives a reconnect.
- **`BLUETOOTH_CONNECT` is asked for from the equalizer screen and nowhere else.** On API 31+,
  `AudioDeviceInfo.getProductName()` has no remote name to give without it and answers with `Build.MODEL`, so every
  Bluetooth output arrives as plain "Bluetooth" and they share one profile — which still works, and is what the app does
  when the permission is refused. Granting it splits them by name (and therefore changes the key, so a curve made under
  the shared "Bluetooth" profile stops applying — stated in the README). Nothing asks at app start: a dialog on first
  launch, for a label, is how an app gets refused for good.
- **One Rust addition, deliberately tiny**: `Core::eq_points(settings)`. The graph draws one handle per point and the
  flattened FFI record could not say which points those are — `custom_points` is the curve kept *behind* a named preset so
  that Flat stays an A/B switch, not the curve on screen while that preset is chosen. It is one line of
  `EqualizerSettings::points()`, the same function `eq_response_curve` already draws from, so the handles cannot disagree
  with the curve under them.
- **Deviations from the brief.** The Now Playing entry point is an icon button in the control row, not an overflow-menu
  item: Now Playing has no overflow menu, and building one (a new control, an anchor and a dismiss rule) for a single
  destination is not the "small addition" the brief made that conditional on. The point panel's rows are stacked rather
  than a single compact row — at 360 dp a label plus the desktop's 200 dp slider plus its 72 dp value column is 300 dp
  before any gap, which fits only by accident and not at all at a larger font scale; stacked, the slider gets the full
  328 dp (360 dp width) or 379 dp (411 dp width), so the phone's drag resolution beats the desktop's.

## D14. Shuffle: spread, not greedy (phase 19)

The owner: "the shuffle algorithm isnt quite good as it tends to put 2 artists together and alternate". The old
scheduler (`crates/app-queue/src/shuffle/order.rs`'s `pick`/`Counts`/`without_dead_ends`, deleted this phase) always
placed the artist with the most units still waiting among legal candidates — provably optimal for "no two equal
neighbours", but exactly what front-loads big artists into long `A B A B ...` runs once the small ones are used up.
Full writeup, the measured before/after table, the `SPREAD_JITTER` sweep and the known limits: `docs/shuffle.md`.

Replaced with the Spotify-2014 / KTH-2024-thesis "spread" (group by artist, then by album within an artist,
position each unit with `(i + offset) / n + jitter` and flatten by sorting) followed by a bounded local repair pass
that swaps units to clear same-artist boundaries the spread left behind, looking both ahead and behind a clash
(forward-only cannot reach a clash sitting at the very end of the queue). `SPREAD_JITTER = 0.5`, chosen by
simulation over the brief's suggested range — the smallest value that keeps an artist's own spacing from reading as
a periodic beat (CV ≥ 0.25), with margin, and markedly better on a 73%-concentrated library than the narrower
values that edge it out on a realistic one.

Two measured, honest differences from the old guarantee, not regressions hiding behind a loosened test: the
exhaustive small-N spacing test now allows at most one clash above the true minimum (914 of 14,240 cases land
there, none further, because a repair that only ever swaps two units cannot reach the rare clash that needs two
coordinated swaps at once); and album spacing within one artist's own run is a measured tendency (mean 0.4
same-album neighbours per cycle on an adversarial fixture) rather than a guarantee, because nothing plays `repair`'s
role for album boundaries — only the artist-level complaint the owner actually raised gets the hard guarantee.

Follow-ups not done here: featured artists (needs `Track` to carry every credited artist, not just the primary
one, before a feature can be kept off the same spot as a solo track by the same artist) and a "recently played"
memory across shuffle cycles.

## D15. Visual identity: logo, rust accent, Manrope, one 16 px scale (phases 20a, 20b)

The owner asked to beautify the desktop and phone apps with a style guide and a better logo, reviewed three drafts, and
settled on 2026-12-03: the ring-and-hook mark "A bird, a note and a letter" (his words: the first version, after he
saw a real-bird alternative and preferred this one), a rust accent, Manrope as the interface font, a 16 px body on both
platforms, and no illustrations anywhere in the product. The whole guide is `docs/design/` (PDF, interactive HTML, the
logo SVGs, a README with every token); the static fonts are `assets/fonts/manrope/`.

Before: no font and no type scale on the desktop (everything the platform UI font at 16 px, two weights), a generic sky-blue
accent, three nearly identical greys separated by 1 px rules, and an icon that was a sand-coloured chick on navy that blurred
at 16 px. After: warm neutrals and one rust accent from the dunlin's summer back, one bundled typeface with three weights
and tabular figures for numbers, one eight-step scale shared with the phone, tone-based depth, a 4 px grid.

One measured correction made along the way, and a rule that came from it: the first light accent `#b8481a` was 4.32:1 on
the light hover tone, but a playing row's title is accent TEXT on that tone and needs 4.5:1; the first contrast table
checked that pair against the 3:1 UI bar. The light accent is now `#a23d10`: the first fix, `#b24212`, cleared 4.5:1 on the hover tone but was only 4.13:1 on the selected-row tone (`surface_active`), a pair the contrast paragraph had not named; phase 20a found it with a test and darkened the accent. A check of an accent used as text must therefore cover every surface the text can sit on, selected rows included. An accent used as text is checked at 4.5:1 on
every surface it sits on.

Not decided or proven: how gpui renders bundled static Manrope on each platform, and the fallback for scripts Manrope does
not cover (CJK, Arabic, Hebrew, Thai, Devanagari); both are checked by phase 20a with screenshots.

## D16. Vibes: a customisable Appearance panel that can follow the music (phases 21a to 21c)

The owner asked for a customisable "vibes" settings panel and for the accent to respond to the music and album art. Scope
as drawn in `docs/design/README.md`: six vibes (Dunlin, Dusk, Studio, Cover art, Daylight, Clear) and controls for theme,
accent (eight presets, a custom hue, or Follow the music), surface tint, corners, density, the Now Playing backdrop and
contrast. The typeface, scale, weights, icons, layout and text size are deliberately not customisable.

Every choice passes through one contrast guard that moves an accent's lightness until its pairs pass, so no setting can
make the app unreadable. The guard and the cover-colour extraction are pure functions in a new shared crate (`vibes`), so
the desktop and the phone render identical resolved tokens; settings schema version 16 stores the choices. An HTML
prototype in the style guide runs the real algorithm: an exhaustive loop over every combination (5,376) found zero failures,
and the same loop written as a Rust test is the acceptance test for 21a. Extraction quality on real TIDAL covers, a smooth
accent change in gpui and Compose parity are unproven until 21b and 21c.

## D17. Audio buffering and an optional local audio cache (phases 22a, 22b); supersedes D2 for the owner's own builds

The owner drives with the Android app and reports that playback "many times stops for a brief second and then continues", and asked for
caching of music, knowing it is against TIDAL's terms. D2 said no audio caching in any release; this is the owner's explicit, informed
reversal, so D2 no longer applies to builds he makes for himself. What stays true from D2: Dunlin is unofficial and already plays streams
outside TIDAL's player terms, and nothing here is meant for a store release.

Two different things are built, kept apart on purpose:

1. **Read-ahead (22a), always allowed:** the player fetches the current track, and the next one, ahead of time into a temporary spool
   file, and deletes it when the track ends or the queue changes. This is buffering, not storage. It fills the gap where today the
   engine holds only about 4 MB (HTTP, roughly 30 s of lossless) or 3 segments (DASH hi-res, roughly 12 s) ahead of the speaker. A dropped
   connection resumes at the byte it stopped at instead of failing.
2. **A local cache of played tracks (22b), a setting, OFF by default:** completed tracks are kept in the app's private storage up to a size
   limit the owner picks, least recently used first out, and replayed from disk (also with no network). It has no export, no file names
   with titles, a visible size, and a Clear button. It lives in the owner's setting, not in a release default.

Evidence before the fix: the stutter has two possible causes and the app told us about only one. The Android Diagnostics line already
counts audio-track underruns (the phone's audio thread running dry). Nothing counted the network side (the source's buffer running dry).
22a adds that second counter next to the first, so after one drive the Diagnostics screen says which it was.

Cost, said plainly: reading ahead uses mobile data for a track that may then be skipped (up to one extra track), and a played-tracks
cache uses storage up to the limit.
