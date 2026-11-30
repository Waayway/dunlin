# Dunlin for Android

Native Jetpack Compose UI (Material 3) for Dunlin, the unofficial TIDAL client. Phase 9a: every screen is
driven by the `Backend` interface and a deterministic `FakeBackend`, so no network, no TIDAL account and no
audio engine are involved yet. Phase 8 swaps in `RustBackend` over the UniFFI bindings of the shared Rust core.

Dunlin is an unofficial third-party client. No TIDAL branding, logos or colours are used. English only.

## Build

Everything comes from nix (JDK 21, Gradle 8.14.6, Android SDK 36 with build-tools 36.0.0, `adb`):

```sh
cd apps/android
nix develop .            # or: direnv allow && direnv exec . bash
./gradlew :app:testDebugUnitTest :app:lintDebug :app:assembleDebug
```

`direnv` works too: `apps/android/.envrc` is `use flake`, so `direnv exec . ./gradlew ...` from `apps/android`
gives the same shell. The Android SDK licence is accepted in `flake.nix`
(`config.android_sdk.accept_license = true`) — that is the only unfree package involved, and accepting it there
is what makes the shell build unattended.

Two things the flake sets that a plain checkout would get wrong:

- `GRADLE_USER_HOME` points at `apps/android/.gradle-home`, so every cache stays inside the worktree.
- `android.aapt2FromMavenOverride` points at the nix `aapt2`. AGP otherwise downloads a prebuilt `aapt2`
  from Maven, which cannot run on NixOS.

The androidx versions in `gradle/libs.versions.toml` are pinned below the newest releases on purpose: the
current Compose, `core-ktx` and `lifecycle` builds require AGP 9.1 and `compileSdk 37`, and this project is on
Gradle 8.14.6 with AGP 8.13.2. Lint reports those as `GradleDependency` / `NewerVersionAvailable` warnings;
moving up means moving to AGP 9 and Gradle 9 first.

To check an APK after building it:

```sh
aapt2 dump badging app/build/outputs/apk/debug/app-debug.apk | grep -iE 'sdkversion|launchable|^package'
```

## Build types (judge speed on `staging`, not on `debug`)

| | `debug` | `staging` | `release` |
|---|---|---|---|
| application id | `com.vanwaaij.dunlin` | `com.vanwaaij.dunlin.staging` | `com.vanwaaij.dunlin` |
| `debuggable` | yes | **no** | no |
| R8 (`isMinifyEnabled`) | no | **yes** | yes |
| resource shrinking | no | yes | yes |
| signed with | debug key | debug key | nothing yet |
| installs with `adb install` | yes | yes | no |

A debug APK is debuggable and unminified, and Compose is several times slower in it than in a
real build — so "the transitions are slow" measured on a debug build is partly measuring the debug
build. `staging` is the release configuration (R8, shrinking, not debuggable) signed with the debug
key, so it sideloads with no keystore to manage.

The `.staging` application-id suffix is there for one reason: it makes staging a *different package*
to the package manager, so both builds sit on the phone at once and can be compared back to back
without uninstalling. The launcher activity keeps its name, so only the package id changes:

```sh
./gradlew :app:assembleStaging
adb install -r app/build/outputs/apk/staging/app-staging.apk
adb shell am start -n com.vanwaaij.dunlin.staging/com.vanwaaij.dunlin.MainActivity

# and the measurement commands take the staging id too:
adb shell dumpsys gfxinfo com.vanwaaij.dunlin.staging reset
```

R8 keep rules are in `app/proguard-rules.pro`. Two things are kept for reasons that are not
obvious: the enum constant *names* under `com.vanwaaij.dunlin` (settings are persisted by
`Quality.name` / `ThemeChoice.name`, and the theme chips show those names), and the whole
`com.sun.jna.**` / `uniffi.**` surface that phase 8's Rust bridge will resolve by name at runtime.

## Android Auto and resuming in the car

The owner's complaint: "TIDAL doesn't just start playing when I step into my car; I always have to
select a song." Two separate things have to be true for that to work, and only one of them is ours.

**1. Android Auto's own setting decides *when* music starts.** Phone Settings → Connected devices →
Android Auto → Startup → **"Start music automatically"** (on by default, works over USB and
wireless). When a drive starts, Android Auto asks the *last used* media app to resume, through its
media session. No app and no car can turn that setting on, and a media app must **not** start
playing by itself when Android Auto connects — the Android for Cars documentation is explicit about
it, so Dunlin has no `CarConnection` watcher and no connect-triggered autoplay.

**2. The app has to still know what was playing.** That is ours, and it is what this phase builds:

| piece | file |
|---|---|
| the media session Android Auto talks to | `playback/PlaybackService.kt` (`MediaLibraryService`) |
| the player it drives, over the existing `Backend` | `playback/DunlinPlayer.kt` (`SimpleBasePlayer`) |
| the browse tree (Recent, Playlists, Albums, Favourites, Search) | `playback/BrowseTree.kt` |
| what gets remembered, and when | `resume/ResumeRecorder.kt`, `resume/ResumeWrite.kt` |
| where it is remembered (atomic, versioned, corrupt-tolerant) | `resume/FileResumeStore.kt`, `resume/ResumeCodec.kt` |
| whether a resume request starts music | `resume/ResumePolicy.kt` (pure, one test per row) |
| the one code path every resume request takes | `resume/ResumeController.kt` |
| the screen, the log and the deep link | Settings → **Android Auto and car** |

The queue, the current item, the position, shuffle/repeat, the context and a metadata snapshot
(title, artist, album, duration, artwork URI) are written to the app's internal storage on every
track change, play/pause, queue edit and mode change, plus the position alone every 5 seconds while
playing, and on activity `onStop`, service `onDestroy`/`onTaskRemoved` and `Player.release`. It is
**never** cleared by playback itself — not when a track ends, not when the queue runs out — only by
"Clear listening state" in Settings or an explicit logout. A 500-track queue is about 45 KB and
takes ~14 ms to write.

```sh
# The resume state on the phone, as the app stores it:
adb shell run-as com.vanwaaij.dunlin cat files/resume/resume-session | head -8
adb shell run-as com.vanwaaij.dunlin cat files/resume/resume-position

# Every resume decision, as it happens:
adb logcat -s DunlinCar
#   I DunlinCar: session: Android Auto connected (com.google.android.projection.gearhead)
#   I DunlinCar: resume: com.google.android.projection.gearhead asked -> played: resuming "Blue Hour" at 1:23

# What the system thinks of our session:
adb shell dumpsys media_session | sed -n '/com.vanwaaij.dunlin/,/^$/p'
```

### Owner checklist for the car test

Nothing below can be verified on the build host: it has no phone, no car and no Android Auto. These
are the steps, in order, and what should happen at each one.

1. **Check Android Auto's setting first.** Phone Settings → Connected devices → Android Auto →
   Startup → "Start music automatically" **on**. (Settings → Android Auto and car → "Open Android
   Auto settings" in Dunlin jumps there; if the deep link cannot be resolved it falls back to the
   system settings page rather than crashing.)
2. **Install and prime it.** `./gradlew :app:assembleStaging` (or `assembleDebug`), install, open
   Dunlin, play something for a minute, then close the app with the back gesture or by swiping it
   away. Open Settings → Android Auto and car and check the line
   **"Will resume: &lt;title&gt; — &lt;artist&gt; at 1:23, saved 2 min ago"**. If it says "Nothing stored",
   stop here and send that fact back — the problem is before the car.
3. **Connect the car**, USB first, then wireless.
4. **What to look for.** Android Auto should list Dunlin, and its "Recent" row should show the
   stored track *with its cover*. When the drive starts, playback should begin on its own: the
   notification shows the title, artist, cover and a pause button, and the position advances.
5. **Then read the log.** Settings → Android Auto and car → **"Why did/didn't it start?"** lists the
   last 20 decisions with the time, who asked (`Android Auto`, `System media controls`,
   `Bluetooth media button`, `Test resume now`), the verdict and the reason. Send those lines back.
6. **If you can, also send** `adb logcat -s DunlinCar` from around the time you connected.

**Be honest about what "it works" means here:** the fake backend produces **no sound**. The check is
that playback *starts* — state, notification, advancing position, the right track and position — not
that music is audible. Audio arrives with the Rust engine in phase 8.

"Test resume now" in Settings runs the identical code path (service start → session restore →
`ResumePolicy` → backend) without Android Auto, so most of a bad result can be reproduced on the
sofa.

## Navigation motion

`ui/motion/Motion.kt` holds every duration; `ui/motion/NavTransitions.kt` turns them into the four
`NavHost` lambdas. Three motions, picked from the pair of routes:

| | | |
|---|---|---|
| top-level switch (bottom bar / rail) | fade-through, 90 ms out then 150 ms in, no slide | siblings, so nothing should slide |
| drill-down (album, artist, playlist, queue) | slide in from the end by a quarter width + fade, 220 ms, `FastOutSlowIn`; the pop mirrors it | the direction is the information |
| Now Playing | slide up 250 ms, down 200 ms | it comes up over the app |

Nothing is over 300 ms, which `MotionTest` asserts. Left out, `NavHost` falls back to Navigation
Compose's own default, which is `fadeIn(tween(700))` / `fadeOut(tween(700))` — about 0.7 s per
screen change, and the reason this phase exists. The specs are ordinary `tween`s, so Compose's
`MotionDurationScale` still scales them by the system's animator duration scale: "remove animations"
in Developer options or an accessibility setting turns them off without any code of ours.

## Install and run on a phone

The debug APK is unsigned-for-release but signed with the Android debug key, so it installs by sideloading.
Enable **Developer options → USB debugging** on the phone, plug it in over USB and accept the
"Allow USB debugging" prompt that appears on the phone's screen.

```sh
cd apps/android
nix develop .

# 1. The phone must appear as "device" (not "unauthorized" and not "offline").
adb devices -l

# 2. Build and install (-r replaces an older Dunlin without removing its data).
./gradlew :app:assembleDebug
adb install -r app/build/outputs/apk/debug/app-debug.apk

# 3. Start it without touching the phone.
adb shell am start -n com.vanwaaij.dunlin/com.vanwaaij.dunlin.MainActivity

# Useful afterwards:
adb logcat --pid=$(adb shell pidof -s com.vanwaaij.dunlin)   # app log only
adb uninstall com.vanwaaij.dunlin
```

What to expect: the app opens on Home with a fake catalogue of invented artists and albums. Playback is
simulated — the position ticks and the mini player animates, but no sound is produced; there is no audio
engine until phase 8. "Allow AI-generated tracks" in Settings is off by default; turning it on makes the
AI-tagged fixture tracks playable and brings them back into the Home shelves.

## Measuring smoothness (the phone is the only measuring device)

Nothing about frame times can be measured on the build host: it has no GPU, no device and no emulator. Every
number below comes from the owner's phone. Two independent sources, in order of trust:

**1. `dumpsys gfxinfo` — the platform's own frame histogram.** It needs no build flag and no switch.

```sh
# Reset the counters, then USE the app for a while (scroll a long playlist, switch tabs,
# open an album, open Now Playing), then read them back.
adb shell dumpsys gfxinfo com.vanwaaij.dunlin reset
adb shell dumpsys gfxinfo com.vanwaaij.dunlin | sed -n '/Graphics info/,/^$/p'

# The summary block: "Total frames rendered", "Janky frames" (with its percentage) and the
# 50th/90th/95th/99th percentile frame times. This is the number that matters.
adb shell dumpsys gfxinfo com.vanwaaij.dunlin | grep -E 'Total frames|Janky frames|percentile|Number of'

# Per-frame detail (the last 120 frames, as CSV) when a percentile needs explaining:
adb shell dumpsys gfxinfo com.vanwaaij.dunlin framestats
```

A phone at 120 Hz has an 8.3 ms budget per frame, at 60 Hz 16.7 ms. "Janky frames" counts the frames that
missed it. Compare runs of the *same* build type: a debug APK is far slower than a staging one (see below).

**2. The in-app JankStats readout** (`androidx.metrics:metrics-performance`), for seeing *which screen* janks.
Settings → **Developer → Show frame stats** (debug and staging builds only, default off). It logs one line
every two seconds, and one line per screen as soon as you leave it:

```sh
adb logcat -s DunlinJank
# D DunlinJank: playlist/pl-1: 184 frames, 7 janky (3%), worst 24.3 ms
# D DunlinJank: final now-playing: 96 frames, 0 janky (0%), worst 9.1 ms
```

The same line appears in a small overlay in the top-right corner while the switch is on. The switch is off by
default because the listener itself costs time on every frame; leave it off when taking `gfxinfo` numbers.

To judge *speed*, install the **staging** build, not the debug one: see "Build types" below.

### Compose compiler reports

Which composables can skip a recomposition, and which classes the compiler considers unstable:

```sh
./gradlew :app:assembleDebug -Pdunlin.composeReports
ls app/build/compose-reports/
#   app_debug-classes.txt      <- stable / unstable classes, field by field
#   app_debug-composables.txt  <- restartable, skippable, and which parameters are unstable
#   app_debug-composables.csv  <- the same as a table
grep -c 'unstable class' app/build/compose-reports/app_debug-classes.txt
grep 'restartable scheme' app/build/compose-reports/app_debug-composables.txt | grep -v skippable
```

An *unstable* parameter makes a composable unable to skip, so it recomposes whenever its parent does. That is
why the domain data classes carry `@Immutable` and why the player state is collected as narrow slices.

## Layout

```
domain/        plain Kotlin types mirroring the Rust app-core domain (no Android imports)
backend/       Backend.kt: the only interface the UI talks to; BackendResult; the AI filter
backend/fake/  FakeBackend + the fixture catalogue, seeded so runs are repeatable
backend/rust/  RustBackend stub for phase 8 (no UniFFI dependency yet)
di/            AppContainer: manual DI, picks the backend, owns the settings store; CarDeps
car/           the one log tag (DunlinCar) and the Android Auto settings deep link
playback/      the Media3 session: DunlinPlayer over Backend, the browse tree, audio focus
resume/        what to resume: the durable store, the recorder, the policy and the log
ui/theme/      the only colours, sizes, shapes and type in the app
ui/nav/        routes and the adaptive navigation shell (bottom bar / rail)
ui/screens/    one file per screen + one ViewModel per screen
ui/components/ TrackRow, AlbumCard, MiniPlayer, sheets, badges, …
```
