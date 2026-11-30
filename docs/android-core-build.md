# Building the shared Rust core for Android

Phase 8a. The Android app (`apps/android`, phase 9a) will link this repository's core crates through UniFFI
in phase 8c. That only works if every shared crate compiles for the Android ABIs, so this document is the
reproducible recipe and the list of what is and is not proven.

Nothing here builds the Android *app*: that has its own flake in `apps/android/flake.nix` (JDK, Gradle, SDK).
This is the Rust side only.

## What the devShell gives you

The root `flake.nix` devShell carries the Android cross-compilation toolchain:

- the rust-overlay toolchain is overridden with `targets = [ "aarch64-linux-android"
  "armv7-linux-androideabi" "x86_64-linux-android" ]`, so `rust-std` for all three ABIs is in the sysroot;
- `pkgs.cargo-ndk` for the `cdylib` builds phase 8c/8d need;
- the Android NDK (r30, `30.0.16248370`) from `androidenv.androidPkgs.ndk-bundle`. The Android SDK is unfree,
  so it is imported from a **second** `pkgs` instance that sets `allowUnfree` and `android_sdk.accept_license`.
  The desktop package (`packages.dunlin`) is still built from the plain, free-only `pkgs`: `nix build .#dunlin`
  never evaluates an unfree package;
- per-target env vars, so a plain `cargo check --target <abi>` works with no wrapper:
  `CARGO_TARGET_<ABI>_LINKER`, `CC_<abi>`, `AR_<abi>`, `ANDROID_NDK_HOME`, `ANDROID_NDK_ROOT`.

The API level is **26**, matching `minSdk = 26` in `apps/android/app/build.gradle.kts`. The NDK ships one clang
wrapper per API level (`aarch64-linux-android26-clang`), and the level baked into the linker has to agree with
what Gradle packages, or `libdunlin.so` loads on a phone the Gradle build claims to support and crashes.

Check the shell is wired up:

```sh
direnv allow                       # once, in this worktree
direnv exec . bash -c 'ls $(rustc --print sysroot)/lib/rustlib | grep android'
direnv exec . bash -c '$CC_aarch64_linux_android --version | head -2'
direnv exec . cargo ndk --version
```

## Checking the shared crates

```sh
# The whole table, one line per crate (default target: aarch64-linux-android):
direnv exec . scripts/check-android-core.sh

# Another ABI:
direnv exec . scripts/check-android-core.sh armv7-linux-androideabi
direnv exec . scripts/check-android-core.sh x86_64-linux-android

# A single crate, by hand:
direnv exec . cargo check --target aarch64-linux-android -p app-core
```

`scripts/check-core-deps.sh` is the cheaper guard: it runs `cargo tree` over the shared crates for the Android
target and fails if any of them reaches a desktop-only crate (gpui, cpal, keyring, zbus/mpris, discord,
openssl-sys, native-tls). It is the check that catches a regression at review time, before anyone waits for a
cross build.

```sh
direnv exec . scripts/check-core-deps.sh
```

It resolves the tree for the Android target on purpose: the forbidden crates sit behind
`[target.'cfg(not(target_os = "android"))'.dependencies]` in `app-store` and `integrations`, so on the host
they are legitimately there. Pointing the same script at the host is how to see that it really bites — it
reports `app-store`/`tidal-api` on `keyring` and `integrations` on `zbus`, `mpris-server` and
`discord-rich-presence`, which is exactly the set that is gated:

```sh
direnv exec . scripts/check-core-deps.sh x86_64-unknown-linux-gnu   # expected to FAIL
```

Both scripts print the whole table and then exit non-zero if anything failed, so they are usable as CI gates.

## The crate boundary this enforces

| crate | may name |
| --- | --- |
| `audio-engine` | symphonia, rubato, reqwest/rustls — decode, DSP, the `AudioSink` trait, `NullSink`, `WavSink` |
| `audio-cpal` | `cpal` — `CpalSink` and `CpalDevices`; the only crate allowed to, and not a shared crate |
| `app-store` | `keyring` only under `cfg(not(target_os = "android"))`; the `SecretStore` trait lives in `app-core` |
| `integrations` | `mpris-server`/`discord-rich-presence` only under `cfg(not(target_os = "android"))`; scrobbling is shared |
| `app-ui`, `dunlin` | gpui, and the wiring of `audio-cpal` into the engine's `sink_factory` |

## Desktop is unaffected

The flake change adds targets and tools to the devShell; it changes nothing about how the desktop binary is
built. The gate is unchanged:

```sh
direnv exec . cargo fmt --check
direnv exec . cargo clippy --workspace --all-targets -- -D warnings
direnv exec . cargo test --workspace
nix build .#dunlin --dry-run        # evaluates; the flake change does not rebuild the package
```

## What is proven, and what is not

Proven: every shared crate **compiles** (`cargo check`) for `aarch64-linux-android`, and the crate graph of the
shared crates contains no desktop-only dependency. Compiling is the gate this phase owns.

Not proven: that any of it **runs** on a device or an emulator. There is no `cdylib`, no JNI entry point and no
Android runtime test yet — the agent host has no phone, no emulator (no KVM) and no TIDAL account. Linking a
real `.so`, loading it from Kotlin and playing audio through AAudio are phases 8c, 8d and 9b.

## Phase 8c: the shared library and the bindings

Phase 8a proved the shared crates *compile* for Android. Phase 8c adds the two crates the
Android app actually talks to and the first thing in this repository that **links**:

| crate | what it is |
| --- | --- |
| `dunlin-core` | the headless application facade: a `Core` over the `app-core` service traits, with the app's operations as plain async Rust and `Core::fake(seed)` for a whole app with no network, account or audio device. No `uniffi`, no platform code. |
| `dunlin-ffi` | the UniFFI surface over it: one `DunlinCore` object, the records and enums `dunlin-core` already speaks (exported with `#[uniffi::remote]`, so there is no second copy), a `PlayerListener` and a `SecretStoreCallback` the foreign side implements, and one `DunlinError`. `crate-type = ["cdylib", "staticlib", "lib"]`. |

Both are in `SHARED_CRATES` in the two guard scripts, so the boundary is checked for them
like any other shared crate.

### The versions, and why they are pinned together

`uniffi = "=0.33.0"` (the current release; checked on crates.io at build time) and the
generator is the `uniffi-bindgen` binary **built from `crates/dunlin-ffi` itself**:

```toml
[[bin]]
name = "uniffi-bindgen"
path = "uniffi-bindgen.rs"
```

So the generator's `uniffi` version is by construction the one the library was compiled
against. A separately installed `uniffi-bindgen` at a different version is the classic
UniFFI failure (bindings that call scaffolding symbols the library does not export); this
makes it impossible rather than documented.

### Building the shared library

```sh
direnv exec . scripts/build-android-libs.sh          # release, stripped (the default)
direnv exec . scripts/build-android-libs.sh --debug
```

One `cargo ndk` invocation with `-t arm64-v8a -t armeabi-v7a -t x86_64`, so the dependency
graph is built once and the three links share it, and `-o target/android-libs` so the
output is already in the `jniLibs.srcDirs` layout Gradle wants:

```
target/android-libs/arm64-v8a/libdunlin_ffi.so
target/android-libs/armeabi-v7a/libdunlin_ffi.so
target/android-libs/x86_64/libdunlin_ffi.so
```

`RUSTFLAGS=-C strip=symbols` is set by the script. It strips the symbol *table*, not the
`#[no_mangle]` scaffolding exports UniFFI needs (those are dynamic symbols), which is what
takes the release library from tens of megabytes to a few.

### Generating the bindings

```sh
direnv exec . scripts/gen-bindings.sh
```

Library mode: the generator reads the UniFFI metadata out of the compiled host cdylib
(`target/debug/libdunlin_ffi.so`), so there is no `.udl` file to keep in step with the
Rust and no way to generate bindings for a surface the library does not have. Output —
**not committed**; regenerate it, never edit it:

```
target/bindings/kotlin/uniffi/dunlin_ffi/dunlin_ffi.kt
target/bindings/swift/dunlin_ffi.swift
target/bindings/swift/dunlin_ffiFFI.h
target/bindings/swift/dunlin_ffiFFI.modulemap
```

`ktlint` and `swift-format` are not in the devShell, so the generator prints one warning
per language and emits unformatted (but valid) code. Add `pkgs.ktlint` to the devShell if
that ever matters; it changes nothing about what compiles.

The Kotlin side needs `net.java.dev.jna:jna` (with the `@aar` classifier on Android) and
`org.jetbrains.kotlinx:kotlinx-coroutines-core` at runtime — UniFFI's async support maps
a Rust `async fn` onto a Kotlin `suspend fun`.

### What `dunlin-ffi` exports

A Kotlin `RustBackend : Backend` is a thin adapter: one `Backend` member per exported
function, `playerState: Flow<PlayerState>` built from `subscribe(listener)`, and
`BackendResult` from a `try`/`catch` around `DunlinException` (UniFFI maps a Rust error
enum onto a Kotlin exception hierarchy, so the *adapter* is where throwing stops — no UI
code ever sees one). The surface table is in
`reports/phase-8c.md`.

### What is proven, and what is not

Proven in phase 8c: `dunlin-core` and `dunlin-ffi` `cargo check` for all three ABIs; the
release `libdunlin_ffi.so` **links** for all three; the Kotlin and Swift bindings generate
from the built library; and every exported function is called from a Rust test
(`crates/dunlin-ffi/tests/exports.rs`) through the same object, records, enums, error and
callback types the bindings use.

Not proven: that any of it runs on a device or an emulator. This host has no phone, no
emulator (no KVM) and no TIDAL account. Loading the library from Kotlin on a device,
`MediaSessionService` and audio through AAudio are phases 9a and 9b.

### Proving the Kotlin side without a phone

```sh
direnv exec . scripts/check-kotlin-bindings.sh
```

It regenerates the bindings, compiles them with `kotlinc` against JNA and
kotlinx-coroutines, compiles `crates/dunlin-ffi/kotlin/Smoke.kt`, and runs that on the
JVM against the **host** `target/debug/libdunlin_ffi.so` — a real UniFFI round trip
(constructor, `suspend fun`, records, enums, the error enum), on x86_64 Linux rather than
on Android.

Two things it needs, both of which are easy to get wrong:

- `kotlinc` **and** the JDK come from the devShell, and the JDK has to come from the same
  nixpkgs as the Rust toolchain. A JDK from an older nixpkgs runs against an older glibc
  than the library was linked with, and JNA fails with
  `libm.so.6: version 'GLIBC_2.44' not found`. That is why `pkgs.jdk17` is in the
  devShell rather than left to whatever is on `PATH`.
- the two Maven jars are fetched once into `target/kotlin-check/jars`, so the first run
  needs network (Gradle would do the same).

It earns its keep: the first time it ran it failed to compile, because a record named
`Library` shadowed `com.sun.jna.Library` inside the generated file. Nothing short of
compiling the bindings finds that — the Rust compiles, the bindings generate, and the
Kotlin is broken. The record is now `LibraryPage`.

## Phase 9e: the Gradle side

`apps/android` drives both scripts itself, so there is no step to remember before building
the app. Its own flake has the JDK, Gradle and the Android SDK; the Rust toolchain, the
NDK and `cargo-ndk` are in *this* flake, so each Rust step runs as
`nix develop <repoRoot> --command <script>` — one shell per step, and no assumption about
what was on `PATH` when Gradle started.

| Gradle task | runs | output |
| --- | --- | --- |
| `:app:buildRustLibs` | `scripts/build-android-libs.sh` | `target/android-libs/<abi>/libdunlin_ffi.so` |
| `:app:runUniffiBindgen` | `scripts/gen-bindings.sh` | `target/bindings/kotlin/...` |
| `:app:generateUniffiBindings` | a `Sync` of the above | `apps/android/app/build/generated/uniffi/...` |

```sh
cd apps/android
direnv exec . ./gradlew :app:buildRustLibs :app:generateUniffiBindings
direnv exec . ./gradlew :app:assembleStaging        # both of the above run first
```

Four things about that wiring are load-bearing:

- `android.sourceSets.main.jniLibs.srcDirs` points **straight at `target/android-libs`**, so
  there is no copy of a 4 MiB binary inside `apps/android` and nothing to forget to refresh.
- `preBuild` **and** the `*JniLibFolders*`/`*NativeLibs*` merge tasks depend on
  `buildRustLibs`. The merge task is the one that would otherwise quietly package an APK
  with no native library in it.
- both `Exec` tasks are `outputs.upToDateWhen { false }`. Cargo is the incremental layer; a
  warm run is a few seconds, and this is what makes "the APK was built from this commit"
  true rather than hopeful.
- `runUniffiBindgen.mustRunAfter(buildRustLibs)`, because `gen-bindings.sh` builds the host
  cdylib itself and two cargo processes on one `target/` contend for the lock.

The generated Kotlin is **not committed**: it comes from the compiled library's own
metadata on every build, so there is no second copy of the FFI surface to keep in step.

`debug` and `staging` carry `arm64-v8a` only (size: ~4 MiB of `.so` per ABI on a ~2 MiB
APK); add `-Pdunlin.abi.x86_64` for an emulator. `release` carries all three. The Kotlin
side needs `net.java.dev.jna:jna:<v>@aar` — the **ANDROID** artifact, which is what carries
`libjnidispatch.so` per ABI; the plain jar has desktop natives only and fails to load on a
phone. A packaged APK should list exactly two `.so` names per ABI:

```sh
unzip -l apps/android/app/build/outputs/apk/staging/app-staging.apk | grep '\.so$'
#   lib/arm64-v8a/libdunlin_ffi.so
#   lib/arm64-v8a/libjnidispatch.so
```

One lint note: the generated bindings pick their object cleaner with
`Class.forName("java.lang.ref.Cleaner")`, which Android lint's `NewApi` cannot see through
(the class is API 33, `minSdk` is 26). `apps/android/app/lint.xml` ignores `NewApi` for
`**/generated/uniffi/**` only. The alternative is `android_cleaner = true` in a
`uniffi.toml`, which would also change what `check-kotlin-bindings.sh` compiles.
