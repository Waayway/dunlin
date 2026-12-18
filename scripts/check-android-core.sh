#!/usr/bin/env bash
# Cross-compiles every shared core crate for an Android ABI and prints a PASS/FAIL table.
#
# The shared crates are the ones the Android app will reach through UniFFI (phase 8c), so
# a crate that stops compiling here is a crate that has just picked up a desktop-only
# dependency. `app-ui` and `dunlin` are deliberately NOT in the list: they are the gpui
# desktop shell, and `audio-cpal` is the desktop audio device.
#
# Usage: scripts/check-android-core.sh [target]
#   target  default aarch64-linux-android; also armv7-linux-androideabi,
#           x86_64-linux-android.
#
# Must run inside the devShell (direnv exec . scripts/check-android-core.sh), which
# carries rust-std for the three ABIs and the NDK linker/CC env vars.
# Exit 0 when every crate passes, 1 (after the whole table) when any fails.

set -uo pipefail

TARGET="${1:-aarch64-linux-android}"

# Keep in sync with SHARED_CRATES in scripts/check-core-deps.sh.
SHARED_CRATES=(
    app-core
    app-catalog
    app-queue
    app-radio
    app-actions
    app-keys
    app-loudness
    app-settings
    app-history
    app-http
    app-images
    app-store
    tidal-api
    audio-engine
    audio-cache
    playback
    integration-config
    integrations
    app-fakes
    dunlin-core
    dunlin-ffi
)

if ! rustc --print target-libdir --target "$TARGET" >/dev/null 2>&1; then
    echo "FAIL: no rust-std for $TARGET — are you inside the devShell? (direnv exec . ...)"
    exit 1
fi

log_dir="$(mktemp -d)"
trap 'rm -rf "$log_dir"' EXIT
failed=0

echo "cargo check --target $TARGET"
for crate in "${SHARED_CRATES[@]}"; do
    log="$log_dir/$crate.log"
    if cargo check --target "$TARGET" -p "$crate" >"$log" 2>&1; then
        printf '  %-19s PASS\n' "$crate"
    else
        first_error="$(grep -m1 -E '^error' "$log" | cut -c1-160)"
        printf '  %-19s FAIL  %s\n' "$crate" "${first_error:-see cargo output below}"
        failed=1
        last_failure="$log"
    fi
done

if [ "$failed" -ne 0 ]; then
    echo
    echo "--- cargo output of the last failing crate ---"
    tail -40 "$last_failure"
    exit 1
fi

echo "OK: ${#SHARED_CRATES[@]} shared crates compile for $TARGET"
