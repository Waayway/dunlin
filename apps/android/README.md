# Dunlin for Android

Native Jetpack Compose UI (Material 3) for Dunlin, the unofficial TIDAL client. Phase 9a: every screen is
driven by the `Backend` interface. Phase 9e added `RustBackend`, the same interface over the shared Rust core
through UniFFI; `FakeBackend` stays as the deterministic fixture backend. See "The Rust core" below for which
backend a build runs on.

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
`com.sun.jna.**` / `uniffi.**` surface, which the Rust bridge resolves by name at runtime.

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

## The equalizer, and a curve per output (phase 18)

Owner request, verbatim: "also build the android eq screen. and link the eq to an output. because i want to eq
the car but not my headphones the same way."

**Settings → Equalizer**, and the **Tune** button in Now Playing's control row. It is the desktop's equalizer
page, through a finger: a log 20 Hz–20 kHz graph with gridlines at 100 Hz / 1 kHz / 10 kHz, a ±15 dB axis, the
combined response curve filled lightly, and one numbered coloured handle per point. `docs/equalizer.md`'s "The
Android screen" has the design reasoning; decision D13 has the choices.

| piece | file |
|---|---|
| the axis maths and every hit test (pure, unit-tested) | `ui/screens/equalizer/EqAxis.kt` |
| the graph and its gestures | `ui/screens/equalizer/EqGraph.kt` |
| the point panel, the sliders, the five filter glyphs | `EqPointPanel.kt`, `EqValueSlider.kt`, `EqFilterGlyph.kt` |
| presets, pre-amp, automatic headroom | `EqPresetSection.kt` |
| the Output row, the Default / This output selector, the outputs list | `EqOutputSection.kt`, `EqOutputKindIcon.kt` |
| the state, the intents and the coalesced writes | `EqualizerState.kt`, `EqualizerViewModel.kt` |
| every sentence on the screen | `EqCopy.kt`, `EqOutputNaming.kt` |
| which output is playing | `playback/ActiveOutputs.kt`, `audio/OutputRoutes.kt`, `audio/OutputNames.kt` |

**Touch, in full.** Drag a handle to move its frequency (x) and gain (y). Drag the **curve** and it grabs the
nearest point by frequency, so a thumb does not have to find a 14 dp dot. Double-tap a handle to flatten it.
Long-press an empty spot to add a point there — and because a long-press is not discoverable, there is an
**Add point** button beside the graph too. Pinch over the graph to widen or narrow the selected band (spreading
your fingers widens it, which lowers Q); the **Q slider** below is the reliable way. Every target is at least
48 dp. Points are 1–12, 20 Hz–20 kHz, ±15 dB, Q 0.1–10 — the shared model's own ranges, enforced by the Rust
core on every write, not re-implemented here.

### Which output is playing, and why the service decides it

The equalizer follows the route **automatically and immediately**, including with the app in the background and
the screen off — which is the whole point, because the case the owner described happens in a car.

That is why the `AudioManager` device callback is registered by **`playback/PlaybackService.kt`** and not by the
screen: the service owns the media session and outlives the UI, and a callback owned by a screen would be gone
by the time you were driving. The screen only reads the answer back.

The order, highest first:

1. **The playing `AudioTrack`'s own routed device** (`AudioTrack.getRoutedDevice`, plus its routing-changed
   listener; `audio/AndroidPcmOutput.kt` publishes it through `audio/RoutedOutput.kt`). Whenever there is one it
   wins outright: it is not a guess about which device *should* get the audio, it is where the samples are
   actually going, after the audio policy manager has had its say.
2. `TYPE_BUS` — Android Automotive's own output bus, where the phone *is* the head unit.
3. **Bluetooth** (A2DP, LE headset/speaker/broadcast, SCO) and **USB** (device, headset, accessory).
4. **Wired** — headset, headphones, line in/out, aux.
5. The **built-in speaker**.

Bluetooth and USB share a rank on purpose: **a car over Android Auto is one of those two.** Android Auto is a
projection protocol, not an audio route — the music leaves the phone over the car's A2DP link or its USB cable,
and the device the system reports is the car's own audio device. So there is nothing special to detect, and the
name you will recognise ("VW Discover Media", "Audi MMI") is that device's name.

Keys, which is what a profile is stored under: `bluetooth:<name>`, `usb:<name>`, `wired`, `speaker`, `car`.
Never an address or a handle, so a profile survives a reconnect.

### The Bluetooth name, and the one permission this screen asks for

**On Android 12 (API 31) and up, `AudioDeviceInfo.getProductName()` does not give you a Bluetooth device's own
name unless the app holds `BLUETOOTH_CONNECT`.** The name comes from `BluetoothDevice.getName()`, which is
permission-gated; without the permission the framework has nothing to return and `getProductName()` falls back
to **this phone's model**. `audio/OutputNames.kt` recognises exactly that: a product name equal to `Build.MODEL`
(or blank) is not a name, it is the absence of one.

What happens then: the output is shown as plain **"Bluetooth"** and keyed `bluetooth`, so **every nameless
Bluetooth output shares one profile.** That still works — one Bluetooth curve, one wired curve, one speaker
curve — it just cannot tell the car from the headphones, which is the thing you asked for.

So the equalizer screen, **and only the equalizer screen**, offers a card explaining that and a button that
requests the permission. Nothing asks at app start: a permission dialog on first launch, for a label, is how an
app gets refused for good. Refuse it and nothing breaks; the card stays and the shared profile keeps working.
The manifest entry carries `neverForLocation` — Dunlin never scans for devices and never connects to one, it
reads the name of the route already playing.

One consequence worth knowing: **granting the permission changes the key** (`bluetooth` becomes
`bluetooth:VW Discover Media`), so a curve you made while the output was nameless stops applying to it. Make
the curve after granting, or remake it once.

### Walking through it with no car (debug and staging)

**Settings → Developer → Pretend output** reports a fake route to the Kotlin fake exactly as the real callback
would — "Car (Bluetooth)", "Headphones (wired)" or nothing — so the whole per-output flow is walkable on a
phone with nothing plugged in. Only the Kotlin fake obeys it; on `rust` and `rustfake` the real route is used,
because a second writer of live state would fight the first.

### Owner checklist for phase 18

**Nothing below has been verified on the build host: it has no phone, no emulator, no GPU, no car and no
speakers. Nothing about this screen has ever been *seen*.** What is proven is that it compiles, that it lints,
that the axis maths, the output mapping, the ViewModel and the copy pass 510 JVM tests, and that both APKs
build. Everything else is yours:

1. **Does it look right at all?** Open Settings → Equalizer. The graph, the gridlines, the handle colours, the
   chips and the sliders have been laid out by reading constraints, not by looking at them. Send a screenshot.
2. **Drag feel.** Drag a handle around; drag the curve between handles; double-tap a handle; long-press an empty
   spot; pinch over the graph. Does a drag follow your thumb without lag, and does the sound change as you drag
   rather than after you let go? (The write is coalesced to one per frame — if it feels *stepped*, that number
   is one constant, `EqualizerViewModel.FRAME_MS`.)
3. **The 48 dp targets.** With twelve points on the graph, can you still grab the one you mean?
4. **The car.** Play something, connect the car, and open Settings → Equalizer: the **Output** row should name
   your head unit, with the Bluetooth or USB icon. Tap "Use a separate EQ for &lt;that&gt;", shape it, then
   unplug/disconnect and put headphones on: the headphone sound should go back to the default curve **on its
   own**, and reconnecting the car should bring its curve back with no action from you.
5. **With the screen off.** Start playing, lock the phone, then change the route (plug headphones in, or connect
   the car). The curve must follow with the app in the background — that is `ActiveOutputs` in the service, and
   the one thing a screen-owned callback would get wrong.
   ```sh
   adb logcat -s DunlinService | grep '^.*output:'
   #   I DunlinService: output: VW Discover Media (Bluetooth) key=bluetooth:VW Discover Media
   ```
   That line is the whole answer to "did it notice?". If the key is a bare `bluetooth`, the name was not
   available — see the permission section above.
6. **The Bluetooth name.** Does your car and do your headphones appear by name, or as "Bluetooth"? If the
   latter, use the card's button and check whether the name appears afterwards. **This is the one fact that
   cannot be predicted from here** — it varies with the Android version and with how the device reports itself.
7. **"Outputs with their own EQ"** at the foot of the screen should list every profile with a Remove, including
   ones that are not connected. Removing is immediate and without a confirmation (decision D12).
8. **Automatic headroom and the pre-amp.** Push a band up: with the switch off (the default) that band should
   get *louder*, not the rest quieter — the phase-13 complaint. The hint under the pre-amp should say "Peaks
   above full scale will be limited"; flip the switch and it should turn into the red "May clip: lower the
   preamp".
9. **Send back:** the screenshots, which of 1–8 looked or sounded wrong and what it did instead, plus
   `adb logcat -s DunlinService DunlinCore DunlinAudio` from a route change.

## Sign-in

One ViewModel owns the whole sign-in — `ui/login/LoginViewModel.kt` — and `ui/DunlinApp.kt` routes on
its state: `Checking` draws the splash, `LoggedIn` draws the shell, anything else draws
`ui/routes/LoginRoute.kt`. No screen decides for itself whether the app is signed in, and Settings gets
the *same* instance through `DunlinNavHost`, so the account row and the route cannot disagree.

Two flows, the same two the desktop has:

| | |
|---|---|
| **Device code** (primary) | A six-character code and a page to type it on. The app polls by itself, so there is no "I did it" button; the code's countdown and the poll interval are the server's numbers, read from `Backend.deviceLoginTiming()`. Cancel stops the polling, and so does back. |
| **Hi-res sign-in (paste a link)** (secondary) | Opens TIDAL's sign-in page, then takes the address the browser finished on. The shape is checked locally first (`ui/login/RedirectLink.kt`: an absolute URL with a `code=` parameter and no `error=`), so a wrong paste costs a sentence rather than a round trip. The text survives a rotation. |

The page opens in a Custom Tab (`androidx.browser`), falling back to an `ACTION_VIEW` intent, and then
to a message next to a copy button when the phone has no browser at all. **Your password is never typed
into Dunlin**: the sign-in happens on TIDAL's own pages.

Back from the sign-in choices exits the app. That is deliberate and it is why the login screen is *not*
a `NavHost` destination: with no back stack there is no half-loaded shell to land on.

Signing out is **Settings → Account → Sign out**, with a confirmation. It calls `Backend.logout()` and
clears the listening state in the same action (the same thing as "Clear listening state" in
Settings → Android Auto and car), because a stored queue must not outlive the account that filled it.
While signed out, a resume request from the car answers **"Nothing to resume: sign in"** — in the
notification, in the "Why did/didn't it start?" log and on the "Will it remember?" line — and takes no
audio focus, so it cannot silence whatever else is playing.

### Seeing every state without a TIDAL account (debug and staging)

**Settings → Developer → Fake sign-in** scripts the Kotlin fake. Picking a scenario resets the fake's
session immediately, so the app drops straight to the login screen and plays the script:

| scenario | what it shows |
|---|---|
| Signed in | the default — no login screen at all, the whole app is walkable |
| Device code succeeds | logged out → code `DUNL1N` → two pending polls → signed in (1 s interval) |
| Slow device code | the same with a 5 s interval and six pending polls: the waiting state, properly |
| Code expires | never approved, dies after 30 s → the `Expired` screen |
| Sign-in fails | the second poll returns an error → `Failed` with a retry |
| Offline | asking for a code fails outright, as it does with no connection |

The fake's verification URL is `https://example.com/dunlin-fake-device-login`, deliberately not a TIDAL
address: that button really does open a browser, and a fake sign-in must not send you to a real one.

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

## The Rust core

The app can run on three backends. Which one it builds is `BuildConfig.BACKEND` (the Gradle property
`-Pdunlin.backend=...`; **`staging` and `release` default to `rust`, `debug` to `fake`**), and in a
debug or staging build it can be changed at runtime in
**Settings → Developer → Backend**. The switch takes effect the next time Dunlin starts, because the backend
is built once per process.

| id | what it is | network | sound |
|---|---|---|---|
| `fake` | the Kotlin fixtures of phase 9a | no | no |
| `rustfake` | **the real FFI** over `Core::fake(seed)` — the library, JNA, the records, the error enum, the player subscription | no | no |
| `rust` | the real wiring: sign in, browse TIDAL, play audio | yes | yes |

`rustfake` exists because it separates two failures that otherwise look the same on a phone. If the app shows
fixtures through `rustfake`, the native library loads and the whole bridge works; anything that then goes
wrong with `rust` is login, network or audio, not the FFI.

### How the Rust side gets into the APK

Two Gradle tasks, both of which shell out to the **repository root** flake (this directory's flake has the
JDK, Gradle and the Android SDK; the Rust toolchain, the NDK and `cargo-ndk` are in the root one):

```sh
./gradlew :app:buildRustLibs            # scripts/build-android-libs.sh -> target/android-libs/<abi>/libdunlin_ffi.so
./gradlew :app:generateUniffiBindings   # scripts/gen-bindings.sh -> app/build/generated/uniffi/uniffi/dunlin_ffi/dunlin_ffi.kt

# Iterating on Kotlin only: skip both cargo steps once their outputs exist on disk
# (target/android-libs/<abi>/ and target/bindings/kotlin/). Both tasks are deliberately
# never up-to-date - cargo is the incremental layer, not a Gradle timestamp - so skipping
# them by hand is the only way not to pay for cargo on every unit-test run. Drop the -x
# flags for anything that packages an APK.
./gradlew :app:testDebugUnitTest -x buildRustLibs -x runUniffiBindgen
./gradlew :app:lintDebug -x buildRustLibs -x runUniffiBindgen
```

Both run automatically: `preBuild` and the `jniLibs` merge depend on the first, every Kotlin compilation on
the second. Neither output is committed — the bindings are generated from the built library's own metadata,
so there is no second copy of the FFI surface to keep in step, and `target/android-libs` is cargo's output
directory, pointed at directly by `android.sourceSets.main.jniLibs.srcDirs`.

`debug` and `staging` carry **`arm64-v8a` only**: `libdunlin_ffi.so` is ~15 MiB per ABI (it carries TIDAL, rustls, SQLite
and six decoders) on an APK that is
otherwise ~2 MiB (staging), and every phone involved is arm64. `buildRustLibs` also *links* only those
ABIs, so a staging build is one cargo link instead of three; `assembleRelease` links and packages all three.
For an emulator, add x86_64 for one build:

```sh
./gradlew :app:assembleDebug -Pdunlin.abi.x86_64
```

`release` is unfiltered and carries all three ABIs.

### Check an APK really has the library in it

```sh
unzip -l app/build/outputs/apk/staging/app-staging.apk | grep '\.so$'
#   lib/arm64-v8a/libdunlin_ffi.so      <- the Rust core
#   lib/arm64-v8a/libjnidispatch.so     <- JNA's own native part, from the jna @aar
```

Both have to be there. `libjnidispatch.so` comes from `net.java.dev.jna:jna:<version>@aar` — the plain jar
carries desktop natives only and fails to load on a phone, which is the classic version of this mistake.
The generated bindings ask for the library by the name `dunlin_ffi`, i.e. `libdunlin_ffi.so`, which is what
`cargo-ndk` writes.

## Cover art and playing in the background (phase 9i)

Two things the owner saw on the 62aa390 build: no cover art anywhere, and playback stopping a few
seconds after switching to another app. Both have one cause each.

**Covers.** `ui/components/CoverArt.kt` was still the phase-9a placeholder painter: no screen ever
loaded an image. It now loads one through **Coil 3** (Apache-2.0), with the gradient-and-initial as the
loading, error and empty fallback — the same box, the same size, so nothing in a list reflows when an
image arrives or fails.

| piece | file |
|---|---|
| the one `ImageLoader` for the process (caches, timeouts, crossfade) | `images/CoverLoaders.kt`, built by `di/AppContainer.kt` |
| the host allow-list (https + `resources.tidal.com`, nothing else) | `images/CoverHost.kt`, enforced by `images/CoverHostInterceptor.kt` |
| which CDN size each surface asks for | `images/CoverSize.kt`, `images/CoverUrls.kt`, `images/CoverKind.kt` |
| the fake backend's generated covers | `images/FixtureCovers.kt`, `images/FixtureCoverFetcher.kt` |
| the playlist 2x2 mosaic | `images/PlaylistMosaics.kt`, `ui/components/PlaylistRow.kt` |
| the notification / lock-screen / car artwork | `images/CoilBitmapLoader.kt` |
| counters and failures | `images/ImageCounters.kt`, `images/CoverEventListener.kt` (`DunlinImage`) |

The memory cache is 15% of the app's heap and the disk cache is 128 MB in `cacheDir/covers` — decision
D2 allows cover art and metadata on disk and **no audio**. It is a separate directory from the Rust
core's own `images` cache: two LRUs over one directory would each delete the other's files.

The core hands out one 640 px URL per item (`crates/dunlin-core/src/dto/mod.rs`), so each surface asks
for the variant it needs: 160 px for a list row, 320 px for a shelf card, 640 px for a detail header
and the notification, 1280 px for Now Playing. Only sizes the CDN really serves are requested, and
**the two sets differ**: albums/artists/tracks have 80/160/320/640/1280, playlists have
160/320/640/1080 and no 80 px or 1280 px variant (the desktop hit that 404 in phase 6e).

**Playing in the background.** Nothing started `PlaybackService` except the "Test resume now" button,
and no `MediaController` ever connected to the session. The UI played through `Backend` → the Rust core
→ `AudioTrackSink`, so the process made sound with no foreground service and Android froze it once the
app went to the background. (Phase 9h's report claimed the foreground service kept the process alive;
that was not true of the code.)

`playback/PlaybackLink.kt` now watches `Backend.playerState` and at the **first play** starts the
service and connects a controller. That is what makes Media3 do the rest: in Media3 1.9.4,
`MediaSessionService.addSession` makes `MediaNotificationManager` build its own internal controller,
every player event makes it ask `shouldRunInForeground` (true only when a *connected* controller
reports `playWhenReady` with state `READY`/`BUFFERING`), and when that is true its `startForeground`
calls `ContextCompat.startForegroundService` and then `Service.startForeground` with type
`mediaPlayback` — both in one method, no suspension between them.

```sh
adb logcat -s DunlinService
#   I DunlinService: service: starting for playback (foreground service, mediaPlayback)
#   I DunlinService: controller: connected to the media session
#   I DunlinService: service: notification updated, foreground=true
#   I DunlinService: wake locks: held (cpu + wifi)
#   I DunlinService: stopped: audio focus lost to another app
```

A `PARTIAL_WAKE_LOCK` and (on Wi-Fi) a `WifiLock` are held **only while playing**
(`playback/PlaybackWakeLocks.kt`), each taken for ten minutes and renewed every four, so a leak
expires by itself instead of keeping the phone awake until it is rebooted.

### Owner checklist for phase 9i

Nothing below has been verified here: this host has no phone, no network, no TIDAL account and no
speaker. Install the staging APK, then:

1. **Covers.** Home, Search, Collection (favourites, albums, artists, playlists), a playlist page, an
   album page, the mini player, Now Playing, the lock screen and the notification should all show real
   art. A grey gradient with a letter means *that* item has no cover or its fetch failed — check the
   `covers:` line in Diagnostics, which counts ok/failed/rejected and names the last failure.
2. **Two minutes in the background.** Play something, press Home, lock the phone, wait two minutes. It
   should keep playing; the notification should show the title, artist, cover, play/pause, next,
   previous and a seek bar. If it goes quiet, `adb logcat -s DunlinService` has one line saying why.
3. **Another audio app.** Open one and play something: Dunlin should pause. Close it and press play in
   Dunlin: it should resume. Switching to a *non-audio* app (a browser, a map) must **not** pause it.
4. **Deny the notification permission.** Clear Dunlin's data (or Settings → Apps → Dunlin →
   Notifications → off), play again, and refuse the dialog. Music should keep playing with no
   notification and no lock-screen controls; the app appears under "Active apps" / Settings → Apps →
   Dunlin → Running instead. Dunlin must not ask again.
5. **If it still dies in your pocket**, read `battery:` in Diagnostics. `optimised` is normal; on a few
   manufacturers the system kills apps anyway, and **Open battery settings** in Settings →
   Diagnostics opens the system list where that can be changed. Dunlin never asks for the exemption
   itself.
6. **What to send back:**
   ```sh
   adb logcat -s DunlinService DunlinImage DunlinAudio DunlinCore AndroidRuntime
   ```
   plus **Copy diagnostics** (Settings → Diagnostics). The copied block carries no token,
   no email, no track title and no id.

## Looking like the desktop (phase 9j; re-coloured and re-typed in phase 20a)

Every colour, size, radius and text style in this app is the desktop shell's own, from
`crates/app-ui/src/theme/{dark,light,sizes,type_scale}.rs` (one file per concern since
phase 20a; a single `theme.rs` before it). The phase-9a palette (a muted blue-grey on
`0x0E0F12`) is long gone, and phase 20a moved the desktop itself off its first cyan-blue
accent onto the owner's approved identity: the dark background is `0x101214` and the accent
is the rust `0xE8743B`, bundled in Manrope rather than the platform's own sans.
**`apps/android/docs/theme-parity.md`** is the full account — every token, where it is used,
and every place that still differs with the reason.

Material 3 is still the component framework; what changed is that its colour roles are
mapped from the desktop's tokens in one place, `ui/theme/DunlinColorSchemes.kt`:

| Material role | desktop token | what it colours |
|---|---|---|
| `primary`, `secondary`, `tertiary`, `inversePrimary` | `accent` | the play button, the seek and volume fill, the slider, the switch, the snackbar's action |
| `onPrimary`, `onSecondary`, `onTertiary`, `onError` | `accent_text` | the glyph inside a filled accent |
| `primaryContainer` / `onPrimaryContainer`, the `*Fixed` family | `selection` / `text` | the accent-tinted container |
| `secondaryContainer`, `tertiaryContainer` / their `on…` | `surface_active` / `text` | the selected bottom-bar item, selected chips |
| `background` / `onBackground` | `background` / `text` | every page |
| `surface` / `onSurface` | `surface` / `text` | the top bar, the bottom bar, the mini player, cards, sheets, dialogs, menus, the snackbar |
| `surfaceVariant` / `onSurfaceVariant` | `surface_hover` / `text_muted` | second lines, metadata, unselected labels |
| every `surfaceContainer*`, `surfaceBright`, `surfaceTint` | `surface` | Material's elevation ladder, collapsed: the desktop has one card colour and tints nothing |
| `surfaceDim` | `background` | — |
| `inverseSurface` / `inverseOnSurface` | `surface` / `text` | the snackbar is a card, not an inverted one |
| `error` / `errorContainer` / `onErrorContainer` | `danger` / `surface_active` / `danger` | the desktop colours text and icons with danger, it never fills with it |
| `outline`, `outlineVariant` | `border` | dividers, outlined buttons, text-field borders |
| `scrim` | the **dark** palette's `background` | the veil behind a sheet, dark in both themes |

Three things worth knowing:

- **No dynamic colour.** Material's wallpaper-derived scheme is deliberately not offered: a
  palette that changes with the wallpaper is a different product every time.
- **Manrope, bundled (phase 20a).** The desktop embeds three weights of one typeface, and
  Android now does too (`app/build.gradle.kts`'s `copyManropeFonts`, copied from the repo's
  one `assets/fonts/manrope/`), replacing the platform-sans, five-step scale phase 9j
  shipped. The scale is the desktop's own eight fixed steps (`docs/theme-parity.md`'s type
  table), with the body at 16/22 — still the one size the whole app renders at.
- **Light and dark follow the system**, as the desktop does with `ThemeChoice::System`;
  Settings → Appearance still overrides it either way.

### Owner checklist for phase 9j

Nothing below has been verified here — this host renders nothing, and Compose previews
cannot be viewed on it. Install the staging APK and compare it with the desktop screenshot
you have:

1. **Home and Now Playing, side by side with the desktop.** The page background, the card
   and bar colour, the accent on the play button and the seek bar, and the text sizes: a
   title line should be the same size relative to its row as it is on the desktop.
2. **Light mode.** Settings → Appearance → Light (or the system setting, with Appearance on
   "System"): an off-white page, white cards, the deeper blue accent. Nothing should stay
   dark, and no text should go pale-on-pale.
3. **The cover placeholders.** Turn off Wi-Fi or open an item with no art: the placeholder
   is now the desktop's own gradient, so **the same album should be the same colour on both
   machines**. That is the easiest parity check in the app.
4. **The AI and E badges.** Both are filled pills now, not outlines: "E" and the quality
   label are neutral grey on `surface_active`, "AI" is pale blue on a dark blue. In light
   mode they invert. They sit in a track row and on the Now Playing screen.
5. **A failure's snackbar.** Settings → Developer → Fake sign-in → anything that fails, or
   play an AI-tagged track with "Allow AI-generated tracks" off: the snackbar should be a
   dark card with a red circle-x in front of the sentence — not a light slab.

**What to send back:** a screenshot of each of the five, light and dark where it applies,
next to the desktop shot. Anything that reads as too big, too small or the wrong colour is
a number in `ui/theme/`, not a rewrite — say which screen and what looked wrong.

## When a like is refused (phase 9k)

Liking a song on the phone used to fail **silently**: `Backend.setFavorite` answers with a
`BackendResult`, and every caller threw it away, so a refusal showed nothing and the heart
reverted on the next page load. The desktop had the same bug and phase 6k fixed it there;
this is the same fix, one layer up.

**What you now see when TIDAL refuses a like.** The heart fills the instant you tap it, and
if the write is refused it goes back to what it was and a snackbar says so, at the bottom
of the screen, with a **Retry** button:

```
Couldn't like "Low Tide": HTTP 403 Forbidden: {"status":403,"userMessage":"Not allowed"}
```

The sentence is always `Couldn't <like|unlike> "<title>": <reason>`, where the reason is the
core's own message — the HTTP status and the first 120 characters of TIDAL's answer, with
the URL deliberately left out of it (it carries your user id and a query string). The same
message twice within three seconds shows one card, so a flaky connection and a sweep down a
list cannot bury the screen.

**What you see when the favourites themselves will not load.** The hearts are drawn from
one list that is fetched once per session. If that fetch fails it is retried twice (0.4 s,
then 1.2 s) and then says so once, with a Retry:

```
Couldn't load your favourites: HTTP 503 Service Unavailable: busy
```

Until it succeeds **every heart is a dim outline**, not a hollow one — the app does not know
whether you have liked those tracks and no longer pretends it does. A dim heart is still
tappable, and a tap during the load is sent, not dropped.

**Exactly what to send back**, for a like that does not work:

1. The **snackbar text**, in full. It names the track, the HTTP status and TIDAL's own words.
2. The log, which carries the untruncated cause:

   ```sh
   adb logcat -s DunlinAction DunlinCore
   ```

   `DunlinAction` has one `… refused (track <id>): <cause>` line per attempt — including the
   attempts whose card was de-duplicated away — and `DunlinCore` has what the core saw.
   Neither contains a token, a URL query string or any id but the track id, so both can be
   pasted as they are.
3. Whether the heart **flipped and flipped back** (TIDAL refused the write), **never filled
   at all** (the tap did not reach the app) or **stayed filled with no snackbar** (TIDAL
   accepted it — then the heart is right and it is the favourites *list* to look at next).

A dim outline on every heart plus `Couldn't load your favourites: …` means the list fetch is
what is failing, not the like; the message carries the status.

The same handler covers every other action that can be refused — play, pause, skip, seek,
shuffle, repeat, volume, the sleep timer, add to queue, remove from queue, and the
"Allow AI-generated tracks" switch. Add-to-queue and remove-from-queue get **no** Retry
button on purpose: a second add would append the tracks twice.

## Owner test stages

Seven stages, in this order. Each one says what to look at and what to send back; a stage that fails makes
the later ones meaningless, so stop at the first failure and send that.

The staging APK is built with the **`rust`** backend by default now — the real core against real TIDAL. If
you want the old fixtures-only builds, Settings → Developer → Backend still offers "Kotlin fake" and "Rust
core, fake data"; both take effect on the next app start.

Settings → **Diagnostics** has a **Copy diagnostics** button. It carries the build, which
backend was asked for and which is live, how the native library loaded, how the core came up (including
which certificate store HTTPS trusts), the library load result, the sign-in state, the audio-sink counters,
the `buffering:` line (network stalls and audio underruns, D17/phase 22a — see `docs/audio-buffering.md`)
and the last fifty core errors. It contains **no token, no email, no track title and no id** — the account
appears only as a four-character hash. It is the single most useful thing to paste back from any stage.

```sh
# Every tag this app writes, all at once:
adb logcat -s DunlinCore DunlinAudio DunlinCar DunlinService DunlinImage DunlinStrict AndroidRuntime
# Everything from the app, when the tags are not enough:
adb logcat --pid=$(adb shell pidof -s com.vanwaaij.dunlin.staging)
```

### Stage A — install and open

```sh
adb install -r apps/android/app/build/outputs/apk/staging/app-staging.apk
adb shell monkey -p com.vanwaaij.dunlin.staging -c android.intent.category.LAUNCHER 1
```

Open **Settings → Diagnostics** and read four lines:

| line | what it should say |
| --- | --- |
| `backend asked` / `backend live` | both `rust` |
| `native lib` | `libdunlin_ffi.so loaded, …` — never `FAILED` |
| `core` | `real core, Keystore secrets, settings persisted, history open, covers cached, TLS roots bundled (112)` |
| `library load` | `not attempted: signed out` before stage B, `loaded: N favourite tracks, …` after it |

Send back: the copied diagnostics. If `native lib` says `FAILED`, that line names the exception and is the
whole answer to "which ABI or symbol is missing" — send it and stop here.

There is also **Settings → Diagnostics** on the Kotlin fake and on `rustfake`, and switching to
`rustfake` is still the quickest way to tell "the native library is broken" from "TIDAL is broken": it is the
real FFI over fake data, with no network and no account.

### Stage B — sign in with the device code

The screen itself can be reviewed *before* this stage without an account: Settings → Developer →
Fake sign-in (above) scripts the expiry, failure and offline states.

1. **Device code.** Tap **Sign in with TIDAL**. A code appears with a countdown, and **Open the sign-in
   page** should open a TIDAL page in a browser tab on top of Dunlin.
2. Enter the code there, then come back to Dunlin **without tapping anything**: within one poll interval
   (5 s) the screen should become the shell by itself.
3. **Cancel and back.** Start it again and tap Cancel — the polling stops and the choices come back. Start
   it again and press back instead: the same. Press back on the choices themselves: the app should *close*,
   not show a half-drawn Home.
4. **Rotation.** With a code on screen, turn the phone: the same code, the same countdown continuing, no
   second code.
5. **Font size.** Display → Font size at the largest setting: the code screen should still be readable and
   reachable by scrolling, nothing cut off.
6. **TalkBack**, if you are willing: the code read out character by character, the countdown as a sentence.
7. **Hi-res sign-in.** Sign out (Settings → Account), then the second route: **Hi-res sign-in (paste a
   link)**, sign in on the page that opens, copy the address the browser ends on, paste it back.
8. **Sign out.** Settings → Account → Sign out → confirm: back on the sign-in screen, and Settings →
   Android Auto and car then says "Nothing to resume: sign in".

Send back: at which of those eight points something looked wrong and what it looked like instead; whether
the browser opened on a TIDAL page; and the diagnostics after you are back in the app.

If the sign-in screen shows a red **"Dunlin's player did not start"** card, the core failed to build and
the message on the card is the reason — send it. **Use demo data** on that card switches to the Kotlin fake
for the next app start, so the phone is still usable while the cause is being fixed.

### Stage C — browse real TIDAL

Home, Search, Collection (favourites, albums, artists, playlists), an album page, an artist page, a playlist.

Look for: covers appearing; the quality pill matching your subscription; playlists with no "By …" line where
TIDAL has no creator name (correct, not a bug); the Search screen's playlist section being empty (the core's
search does not return playlists yet); `library load: loaded: …` in Diagnostics.

Send back: anything empty, slow or wrong, with the screen's name.

### Stage D — play a track and hear it

Press play on a track you know.

Look for: **sound**; the position and the seek bar advancing together; a seek landing where you dropped it;
pause and resume; next and previous; the quality pill on Now Playing; the notification and the lock-screen
controls showing the right track, artist and artwork, with working buttons; music ducking (not stopping) for
a navigation prompt; music pausing when you unplug headphones.

Send back: whether there was sound at all, any gap or stutter at a track change, and the `audio sink` line
from Diagnostics — it reads like
`48000 Hz, 2 ch, float, buffer 170 ms, latency 120 ms, 1 open(s), 812 write(s), 37 short, 0 underrun(s)`.
`16-bit` instead of `float` means your output refused float PCM (it still works; worth knowing). Underruns
climbing while you listen is the number that explains a stutter.

If playback stops for a moment and then continues (the owner's report while driving), also send the
`buffering:` line, right above `audio sink:` — it reads like `Network: 3 stall(s), 11.2 s waited; Audio: 0
underrun(s)` and says which of the two possible causes it was: a stall count climbing means the network ran
dry (what Settings → Read-ahead's `Long` option, on by default, is meant to prevent on a weak connection);
an underrun count climbing means the audio thread itself ran dry instead. See `docs/audio-buffering.md`.

Let a playlist or album play all the way to its last track (repeat off, nothing queued after it) and keep
listening: with **Settings → Autoplay** on (the default), it should keep going with similar music instead of
stopping. Turning the switch off and doing the same thing should make it stop exactly as it always did. The
queue screen does not yet mark which tracks autoplay added (the desktop queue page does) — see
`docs/autoplay.md`.

### Stage E — ten minutes in the background

Start something playing, press home, leave the phone alone for ten minutes (lock it), then come back.

Look for: the music still playing (or still paused with the same track, if you paused it); the queue intact;
the position where it should be; the notification still correct.

A paused, *empty* session is different: the service stops itself ten minutes after playback ends with
nothing queued, which is deliberate. A paused session with a queue is never stopped — that is what the car
resumes from.

Send back: whether the queue survived, and whether anything in `adb logcat -s DunlinStrict` appeared while
the app was working (StrictMode logs disk and network on the main thread; it never crashes the app).

### Stage F — kill the app, then the car

1. Play for a minute, then swipe Dunlin away from recents (this must **not** stop the music, and the
   listening state is written at that moment).
2. `adb shell am force-stop com.vanwaaij.dunlin.staging` to be sure the process is gone.
3. Connect Android Auto and run the car checklist above.

Look for: the car showing the last track with a play button *before* anything is playing; pressing play
starting where you left off, **with sound**.

Send back: Settings → Android Auto and car → **"Why did/didn't it start?"** (the last twenty decisions with
their reasons), plus `adb logcat -s DunlinCar DunlinAudio` from around the moment of connecting.

### Stage G — what to send when something fails

Always: **Copy diagnostics**, plus
`adb logcat -s DunlinCore DunlinAudio DunlinCar DunlinService DunlinImage DunlinStrict AndroidRuntime`.

The failures to expect first, and how to recognise each:

| what you see | what it probably is | the line that proves it |
| --- | --- | --- |
| the app opens, then the sign-in screen with a red card | the core did not build | `core: FAILED: …` in diagnostics; the card shows the same text |
| Diagnostics says `native lib: FAILED: … UnsatisfiedLinkError` | the native library is missing or the wrong ABI | that line, and `adb shell run-as … ls lib/` |
| sign-in fails immediately, before the code appears | HTTPS: the bundled certificate roots did not accept TIDAL's chain | `DunlinCore` lines mentioning certificate / unknown issuer; `core:` shows `TLS roots bundled (112)` |
| sign-in works, then everything is empty | the token expired or was refused (401) | the `recent core errors` block in diagnostics |
| a track will not play, with a message | region, AI-blocked or unavailable — the core's own sentence is shown | the snackbar text, and the same text in `recent core errors` |
| playback starts but there is no sound | the `AudioTrack` refused the format, or focus was lost | the `audio sink` line: `0 open(s)` means the sink was never opened; a `last error` there names the refusal |
| the sound stutters | underruns | `underrun(s)` in the `audio sink` line climbing while you listen |
| the app freezes for a moment when something loads | work on the main thread | `adb logcat -s DunlinStrict` during the freeze |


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
simulated on the `fake` and `rustfake` backends — the position ticks and the mini player animates, but no
sound is produced: there is no audio sink on those two. "Allow AI-generated tracks" in Settings is off by
default; turning it on makes the
AI-tagged fixture tracks playable and brings them back into the Home shelves.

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
simulated on the `fake` and `rustfake` backends — the position ticks and the mini player animates, but no
sound is produced: there is no audio sink on those two. "Allow AI-generated tracks" in Settings is off by
default; turning it on makes the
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
ui/theme/      the only colours, sizes, shapes and type in the app, all from the desktop (docs/theme-parity.md)
ui/nav/        routes and the adaptive navigation shell (bottom bar / rail)
ui/screens/    one file per screen + one ViewModel per screen
ui/screens/equalizer/  the graphic EQ: axis maths, the Canvas graph, the per-output profile rows
audio/         the AudioTrack sink, and which output is playing (OutputRoutes, OutputNames)
ui/components/ TrackRow, AlbumCard, MiniPlayer, sheets, badges, …
```
