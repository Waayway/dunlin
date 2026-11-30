#!/usr/bin/env bash
# Builds libdunlin_ffi.so for the three Android ABIs (phase 8c/8d).
#
# This is the first thing in the repository that *links* for Android rather than only
# type-checking: `cargo ndk` drives cargo with the NDK's clang as the linker, and the
# result is the shared library `apps/android` will package in its APK.
#
# Output: target/android-libs/<abi>/libdunlin_ffi.so, laid out the way Gradle's
# `jniLibs.srcDirs` expects, so `apps/android` can point straight at it.
#
# Usage: scripts/build-android-libs.sh [--debug]
# Must run inside the devShell (direnv exec . scripts/build-android-libs.sh).

set -euo pipefail

PROFILE_FLAG="--release"
PROFILE_DIR="release"
if [ "${1:-}" = "--debug" ]; then
    PROFILE_FLAG=""
    PROFILE_DIR="debug"
fi

# `cargo ndk`'s ABI names, and the rust target each one builds. All three by default; the
# environment variable is what lets Gradle link only what the APK it is building packages
# (phase 9h: debug and staging are arm64-only, `release` carries all three), which is the
# difference between one link and three on a four-core builder.
#
#   DUNLIN_ANDROID_ABIS="arm64-v8a" scripts/build-android-libs.sh
read -r -a ABIS <<< "${DUNLIN_ANDROID_ABIS:-arm64-v8a armeabi-v7a x86_64}"

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$ROOT/target/android-libs"

if ! command -v cargo-ndk >/dev/null 2>&1; then
    echo "FAIL: cargo-ndk is not on PATH — are you inside the devShell? (direnv exec . ...)"
    exit 1
fi

mkdir -p "$OUT"

# `-t` once per ABI and `-o` for the jniLibs layout: one cargo invocation, so the
# dependency graph is built once and the three links share it.
#
# RUSTFLAGS strips the symbol table at link time. A UniFFI cdylib exports everything
# through `#[no_mangle]` scaffolding functions, which `-C strip=symbols` keeps (they are
# dynamic symbols, not debug info), so the APK carries a few MB instead of a few tens.
TARGET_FLAGS=()
for abi in "${ABIS[@]}"; do
    TARGET_FLAGS+=(-t "$abi")
done

RUSTFLAGS="${RUSTFLAGS:-} -C strip=symbols" \
    cargo ndk \
    "${TARGET_FLAGS[@]}" \
    -o "$OUT" \
    build $PROFILE_FLAG -p dunlin-ffi

echo
echo "libdunlin_ffi.so ($PROFILE_DIR):"
for abi in "${ABIS[@]}"; do
    lib="$OUT/$abi/libdunlin_ffi.so"
    if [ -f "$lib" ]; then
        printf '  %-13s %s\n' "$abi" "$(du -h "$lib" | cut -f1)"
    else
        echo "  $abi        MISSING"
        exit 1
    fi
done
