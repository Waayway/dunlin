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
