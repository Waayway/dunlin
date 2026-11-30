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
di/            AppContainer: manual DI, picks the backend, owns the settings store
playback/      PlaybackService placeholder (no audio yet)
ui/theme/      the only colours, sizes, shapes and type in the app
ui/nav/        routes and the adaptive navigation shell (bottom bar / rail)
ui/screens/    one file per screen + one ViewModel per screen
ui/components/ TrackRow, AlbumCard, MiniPlayer, sheets, badges, …
```
