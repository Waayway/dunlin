#!/usr/bin/env bash
# Fails if a shared core crate can reach a desktop-only crate.
#
# This is the cheap half of the Android guard: `cargo tree` for the Android target, per
# shared crate, grepped for the libraries that only exist on a desktop. It catches the
# regression that matters — someone adds `cpal`, `keyring` or a D-Bus crate to a shared
# crate — in seconds, without waiting for a cross build. `check-android-core.sh` is the
# expensive half that proves the crates still compile.
#
# Why `--target aarch64-linux-android` rather than the host: the forbidden crates are
# behind `[target.'cfg(not(target_os = "android"))'.dependencies]` in app-store and
# integrations, so on the host they are legitimately present. Resolving the tree for the
# Android target is what makes "gated to desktop" and "not gated" tell each other apart.
#
# Usage: scripts/check-core-deps.sh [target]
# Must run inside the devShell. Exit 0 when the boundary holds, 1 with the offending
# crate, forbidden dependency and the path between them when it does not.

set -uo pipefail

TARGET="${1:-aarch64-linux-android}"

# Keep in sync with SHARED_CRATES in scripts/check-android-core.sh.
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

# Each entry is "<crate name as cargo tree prints it>|<why it may not be shared>".
FORBIDDEN=(
    "gpui-kit|the desktop UI toolkit; only app-ui and dunlin may use it"
    "gpui-pre|the desktop UI toolkit; only app-ui and dunlin may use it"
    "cpal|the desktop audio device; it belongs to audio-cpal"
    "alsa-sys|Linux-only audio; it belongs to audio-cpal through cpal"
    "zbus|D-Bus; Linux only, and MPRIS is desktop-only"
    "mpris-server|MPRIS; Linux only"
    "keyring|the OS keyring; Android uses the Keystore through the FFI"
    "secret-service|Linux secret storage"
    "discord-rich-presence|desktop Discord IPC"
    "openssl-sys|links a system OpenSSL; the core is rustls-only"
    "native-tls|pulls a platform TLS stack; the core is rustls-only"
    "winit|a desktop windowing library"
)

failed=0

echo "cargo tree --target $TARGET (shared crates only)"
for crate in "${SHARED_CRATES[@]}"; do
    tree="$(cargo tree -p "$crate" --target "$TARGET" --edges normal,build --prefix none 2>/dev/null)"
    if [ -z "$tree" ]; then
        echo "FAIL: could not resolve the dependency tree of $crate for $TARGET"
        failed=1
        continue
    fi
    hits=""
    for entry in "${FORBIDDEN[@]}"; do
        name="${entry%%|*}"
        reason="${entry#*|}"
        # `cargo tree --prefix none` prints "<name> v<version>" per line.
        if printf '%s\n' "$tree" | grep -qE "^${name} v"; then
            hits+="    $name — $reason"$'\n'
            failed=1
        fi
    done
    if [ -n "$hits" ]; then
        printf '  %-19s FAIL\n' "$crate"
        printf '%s' "$hits"
        for entry in "${FORBIDDEN[@]}"; do
            name="${entry%%|*}"
            if printf '%s\n' "$tree" | grep -qE "^${name} v"; then
                echo "    path:"
                cargo tree -p "$crate" --target "$TARGET" --edges normal,build \
                    --invert "$name" 2>/dev/null | sed 's/^/      /' | head -12
            fi
        done
    else
        printf '  %-19s ok\n' "$crate"
    fi
done

if [ "$failed" -ne 0 ]; then
    echo
    echo "FAIL: a shared crate depends on a desktop-only crate (see above)."
    echo "Either move the code to a platform crate (audio-cpal, dunlin) or put the"
    echo "dependency behind [target.'cfg(not(target_os = \"android\"))'.dependencies]."
    exit 1
fi

echo "OK: none of the ${#SHARED_CRATES[@]} shared crates reaches a desktop-only crate on $TARGET"
