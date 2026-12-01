# Dunlin: master plan (desktop completion, shared core, Android and iOS, missing features)

Status: plan, 2026-11-29. Owner decisions this plan follows: (1) the daily-use gaps are to be filled; (2) plan the mobile app now
and keep it in the same plan as desktop; (3) a Rust core that also runs on Android is the preferred architecture, with only the UI
exclusive to each platform; (4) plan every missing feature, including other things TIDAL is missing. Research basis:
`docs/research/feature-gap-analysis.md` (commit 2571a7a) and the gpui/mobile research summarised in section 3.

## 0. Principles

- One Rust core, many thin shells. All business logic (catalog, playback decisions, queue and shuffle, scrobbling, settings, cache,
  the TIDAL session) lives in Rust crates that compile for desktop, Android and iOS. Each platform writes only its UI and its
  platform edges (media session, background audio, keystore, notifications).
- The audio decoder/engine is shared Rust. Desktop already uses cpal; mobile uses the platform output (AAudio/Oboe on Android,
  AVAudioEngine on iOS) through a thin device trait. Decoding (symphonia), DASH parsing and the gapless state machine are shared.
- Trait boundaries stay as they are (AGENTS.md): UI talks to services through traits, tests use fakes, no test needs TIDAL or network.
- The desktop app keeps shipping on every merge. Mobile work never breaks desktop; it adds crates and an FFI surface first.
- Every feature is planned with: user value, which crate owns it, which platforms, test plan, and an owner-verifiable check.

## 1. Architecture target

```
crates/app-core        domain types, service traits (no platform code)              [shared]
crates/tidal-api       TIDAL HTTP/JSON, PKCE/device login, mapping                  [shared]
crates/app-catalog     NEW: catalog services, caching, search, shuffle, radio logic  [shared]
crates/app-queue       NEW: queue model, shuffle v2, crossfade plan, sleep timer    [shared]
crates/audio-engine    decode, gapless, DSP (EQ), ReplayGain, crossfade mixer,      [shared]
                       speed, the AudioSink device trait, NullSink and WavSink
crates/audio-cpal      device output for desktop (today's cpal code)                 [desktop]
crates/audio-android   AAudio/Oboe device impl + foreground service hooks           [android]
crates/audio-apple     AVAudioEngine device impl                                    [ios]
crates/app-store       persistence (SQLite via rusqlite; history, settings, cache)  [shared]
crates/integrations    scrobbling, presence, control API                            [shared; per-platform edges]
crates/dunlin-ffi      NEW: UniFFI surface (Kotlin + Swift bindings), async bridge  [shared, mobile]
crates/app-ui          gpui desktop UI                                              [desktop]
apps/android           Kotlin + Jetpack Compose UI, MediaSessionService             [android]
apps/ios               SwiftUI UI, AVAudioSession, MPNowPlayingInfoCenter           [ios]
```

Rules: the core crates may not depend on gpui, Android or Apple frameworks. A CI check (`cargo tree`) enforces it.

## 2. Phased roadmap

Dates are effort estimates for one owner plus parallel agent workers, not calendar commitments.

### Phase 7: daily-use gaps (desktop first, all shared where possible)

- 7a Sleep timer (5/15/30/45/60 min, end of track, fade-out 10 s). Shared: `app-queue`. UI: player bar menu, Now Playing.
- 7b Track and album sorting: title, artist, album, duration, date added, release date, popularity; per list, remembered. Shared
  sort model, UI sort menu on track lists and favorites/library.
- 7c Shuffle v2: never repeats a track in a session until the list is exhausted; avoids the same artist back to back when possible;
  modes Shuffle, Shuffle keeping album runs, Shuffle keeping artist runs; a "reshuffle" button that does not restart playback. Pure
  algorithm in `app-queue` with property tests (no repeats, spacing constraints, determinism with a seed, coverage of every track).
- 7d Smart radio: playlist-aware seed (genres and era of the whole queue, weighted to the recent tracks), instead of last-track-only.
  Uses TIDAL's radio/mix endpoints as candidates; ranking is ours. Tests with fake candidates.
- 7e Crossfade (0-12 s) with equal-power ramps; respects gapless when set to 0. Engine: two decoders overlapped in the shared mixer.
  Tests with synthetic signals (energy envelope of the overlap).
- 7f Loudness leveling for untagged tracks (EBU R128 measurement, target -14 LUFS, configurable); ReplayGain stays the first choice.
- 7g ~~10-band equalizer~~ superseded by phase 11's graphic, parametric equalizer (see `docs/equalizer.md`): 1-12 freely placed
  points (peak, low/high shelf, low/high-pass), presets (Flat, Bass, Vocal, Acoustic, Rock, Classical, Custom), a pre-amp, safe
  gain staging (no clipping above 0 dBFS, automatic headroom). DSP in `eq-design`/`audio-engine`; graph UI page in settings.
- 7h Playback speed (0.5-2.0) with pitch preservation optional (time-stretch later); default 1.0.
- 7i Block artists and tracks (local filter in `app-catalog`), prefer clean album versions, keep-awake inhibitor (logind/Windows/mac),
  "My activity" page (top artists and tracks per month, from `app-history`).
- 7j Command palette (Ctrl+K / Cmd+K): play, search, go to any page, toggle settings. Shared action registry: the same actions power
  keyboard shortcuts and mobile menus.
- 7k Keyboard shortcut editor (desktop only).

### Phase 8: shared core extraction and the FFI (prerequisite for mobile)

- 8a Split the device out of `audio-engine` into `audio-cpal`; `audio-engine` keeps the name and the pure logic (a rename to
  `audio-core` would touch every import for no gain, so it was dropped). Desktop behaviour must stay byte-identical in tests
  (golden test on rendered sample buffers).
- 8b Move catalog, queue and store behind traits with no gpui types; add a `headless` integration test that drives the whole app
  without any UI (login with a fake session, search, play, queue, scrobble).
- 8c `dunlin-ffi` with UniFFI 0.29+ (check the version at build time): async functions for catalog and playback control, callback
  interfaces for player state, lyrics and errors. A C-ABI fallback is not needed unless UniFFI blocks us. Bindings generated into
  `apps/android` (Kotlin) and `apps/ios` (Swift).
- 8d Build pipeline: `cargo ndk` for arm64-v8a, armeabi-v7a, x86_64 (Android); `xcodebuild -create-xcframework` for iOS device and
  simulator (Apple Silicon). Nix devShells for both. CI job builds both targets on every merge to `main`.
- 8e Secrets: Android Keystore and Apple Keychain via a trait implemented in Kotlin/Swift and handed to Rust through a callback;
  never stored in plain files on mobile.

### Phase 9: Android app (Kotlin + Jetpack Compose)

Chosen UI: Jetpack Compose with Material 3 (the mainstream, well-supported path; Element X and Bitkey ship this pattern with Rust cores).
gpui-mobile is kept as a documented alternative (section 3) and is not the default: it is experimental (no complete IME, accessibility
or lifecycle support) and would make the Android app the only gpui app in the family.

- 9a Scaffold: Gradle Kotlin DSL, Compose, Hilt or manual DI, the UniFFI bindings from 8c; login (device code and paste-redirect
  flows, same as desktop); token in the Keystore.
- 9b Playback service: `MediaSessionService` with `MediaSession` (lock screen, notification, Bluetooth, Android Auto metadata),
  foreground service type `mediaPlayback`, audio focus and ducking handled in the shared device trait, wakelock only while playing.
- 9c Screens (mirrors desktop): Home, Search, Album, Artist, Playlist, Collection, Queue, Now Playing (fullscreen with lyrics),
  History, Settings. Compact, medium and expanded layouts (phone portrait, phone landscape, tablet/fold).
- 9d Offline: local cache of metadata and covers (shared store); audio caching is an OPEN POLICY QUESTION (section 5), not in the first
  release.
- 9e Android Auto: media browse tree and playback controls (`MediaLibraryService` callbacks); tested with the Desktop Head Unit.
- 9f Widgets (now playing, quick play), Quick Settings tile (play/pause), app shortcuts.
- 9g Release: signed APK/AAB, Play Store listing (no TIDAL branding; "unofficial client" wording), internal testing track first.

### Phase 10: iOS app (SwiftUI)

- 10a Scaffold: Xcode project generated from `apps/ios`, UniFFI Swift bindings, Keychain token storage.
- 10b Playback: `AVAudioSession` (playback category, interruptions, route changes), `MPNowPlayingInfoCenter` and
  `MPRemoteCommandCenter` (lock screen, Control Center, AirPods), background audio mode, CarPlay (`CPNowPlayingTemplate`) after
  the phone app is stable.
- 10c Screens mirror Android. Adaptive layouts for iPhone and iPad.
- 10d Widgets and Live Activity (now playing) once playback is stable; App Intents (Siri/Shortcuts "play X").
- 10e TestFlight beta, then App Store (same naming rules).

### Phase 11: the ecosystem around the core

- 11a Local control API on desktop (localhost first, token file; then LAN with pairing): JSON over HTTP + WebSocket for now playing,
  transport and queue. Lets a phone, watch or script control Dunlin. Schema versioned and documented.
- 11b Pebble/watch: small lyrics and transport client over the control API (rl-mobile shows the demand).
- 11c Cast (Chromecast, DLNA) on desktop and Android (Cast SDK on Android via a platform edge).
- 11d Scrobbling everywhere: the same Last.fm/ListenBrainz code in the core runs on mobile.
- 11e Visualiser on desktop (phase 4 of the original plan), optional on Android.

### Phase 12: other features TIDAL is missing (candidates, each needs a separate decision)

- Local library import and merge (FLAC/MP3 folders alongside TIDAL in one queue; the phone version = same local files). Out of TIDAL's
  scope; we can add it because the engine already decodes local files (`audio-engine` tests use local files).
- Lyrics improvements: word-level and syllable-level timing where the source provides it (rl-mobile shows the demand), translation
  lines, lyric share cards.
- Better metadata: credits from more sources (MusicBrainz), artist bios, release notes; "Why am I hearing this?" for recommendations.
- Listening stats: year in review (local), top genres, listening clock.
- Collaborative and shared playlists or queues (Jam-like) through the control API between our own apps (not TIDAL's servers).
- Privacy: a private session (no scrobbling, no history) on all platforms; per-platform data export and delete.
- Accessibility: screen reader labels, large text, high contrast theme, reduced motion.
- Localisation (English first; Dutch and German next; the owner is Dutch).

## 3. gpui on Android: the decision

- Findings (research, 2026-11-29): Zed Industries lists Android as not planned (issue #43207 stays open on their roadmap as "Wide Scope").
  Community work exists: Zdroid (a Zed port with a `gpui_android` backend, Vulkan), and the Longbridge `gpui-mobile` crate (wgpu Metal on
  iOS, wgpu Vulkan/GL on Android, targets `gpui-pre` 0.3.4, same GPUI Kit family we already use). Longbridge says mobile IME composition,
  accessibility and lifecycle hooks are NOT complete yet.
- So gpui on Android is possible but experimental, and it would tie the mobile UI to a framework without mobile maturity.
- Decision: the mobile UI is native (Compose and SwiftUI) on top of the shared core. This matches Element X and Bitkey, gives real
  Android Auto/CarPlay/widgets/notifications integration, and keeps the Rust core as the single source of truth.
- Checkpoint: after Phase 8 (core extraction), run a time-boxed spike (2 weeks) of gpui-mobile with the Dunlin home page on a real
  Android device. If it passes IME, lifecycle and audio-focus tests and the owner wants a single-codebase UI, we can revisit. Until then,
  Compose.

## 4. Testing and verification strategy

- Core: unit tests and property tests (shuffle, queue, sort, sleep timer, EQ gain staging, loudness), golden audio tests (rendered
  buffers compared to stored hashes), a headless integration suite with fakes (no network).
- FFI: generated bindings compile in CI; a Rust test calls every exported function through the generated surface where possible.
- Android: JVM unit tests for ViewModels, Compose UI tests on an emulator (CI), a manual device checklist before each release
  (lock screen, audio focus with a phone call, Bluetooth, Android Auto Desktop Head Unit).
- iOS: XCTest for view models, UI tests in the simulator, device checklist (AirPods, CarPlay simulator, interruptions).
- Desktop: unchanged gate (fmt, clippy, tests, Nix build, headless screenshots, owner check on Hyprland).
- Every phase ends with: all gates green, screenshots or device recordings in the report, and an owner-verifiable list.

## 5. Policy and open decisions (owner)

1. Offline audio caching on mobile: TIDAL's offline entitlement is DRM-gated; do we want it at all, and only if TIDAL allows it?
2. Hide AI-generated tracks setting (mirror TIDAL's block toggle)?
3. Mobile distribution: Play Store and App Store with an "unofficial client" listing and a grey-area review, or sideload only first?
4. Local-file import (phase 12): include in v1 of the core or leave for later?
5. Which Phase 7 items go first: my order is 7a sleep timer, 7b sorting, 7c shuffle v2, then 7e crossfade.
6. Naming on mobile: "Dunlin" stays; no TIDAL logos or branding in store assets.

## 6. Risks

- TIDAL's API is unofficial and can change or block; every platform depends on the same tidal-api crate, so one fix covers all.
- Audio on Android is fragmented (AAudio/Oboe latency, Bluetooth codecs); the device trait isolates it but needs real-device testing.
- FFI maintenance cost (Kotlin/Swift callbacks, async); keep the surface small and typed, and generate it.
- Scope: this plan is large. The order above delivers daily-use value on desktop first and keeps mobile behind a working core.

## 7. Immediate next steps (proposal)

1. Phase 7a and 7b in parallel on desktop (small, shared where possible: sleep timer state in `app-queue`, sorting in `app-catalog`).
2. Phase 7c shuffle v2 as its own worker with property tests.
3. Phase 8a (split `audio-engine`) after 7a-7c merge, so the split is not mixed with feature work.
4. Owner decisions in section 5 (at least 1, 3 and 5) before Phase 9 starts.
