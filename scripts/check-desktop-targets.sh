#!/usr/bin/env bash
# Type-checks the OS-independent crates for the macOS and Windows targets, from Linux.
#
# WHAT THIS PROVES, EXACTLY: `cargo check` for a cross target type-checks the Rust in the
# listed crates and their dependencies. That is all. It does NOT link, it does NOT build
# gpui's Metal or DirectX backend, and it cannot run anything. A green table here means
# "the Rust in these crates is valid for that target", not "Dunlin builds on a Mac".
#
# `app-ui` and `dunlin` are deliberately NOT checkable here: they pull gpui's platform
# backend, which needs the Apple SDK (objc2 + Metal headers via `cc`) or MSVC. Those two
# are built for the first time on the owner's machine — see docs/macos-build.md.
#
# Usage: direnv exec . scripts/check-desktop-targets.sh [target ...]
#   default targets: aarch64-apple-darwin x86_64-apple-darwin x86_64-pc-windows-gnu
# Exit 0 when every crate that *could* be checked passed, 1 otherwise. A target with no
# rust-std installed is reported as SKIPPED, not as a pass.

set -uo pipefail

TARGETS=("$@")
if [ "${#TARGETS[@]}" -eq 0 ]; then
    TARGETS=(aarch64-apple-darwin x86_64-apple-darwin x86_64-pc-windows-gnu)
fi

# The crates with no window system and no audio device in them. This is the same boundary
# `check-core-deps.sh` guards for Android, minus the mobile-only bits: it is the half of
# the workspace whose correctness for another OS can be checked without an SDK.
CHECKABLE=(
    app-core
    app-catalog
    app-queue
    app-radio
    app-actions
    app-keys
    app-loudness
    app-settings
    app-history
    app-images
    app-store
    tidal-api
    audio-engine
    playback
    integration-config
    integrations
    app-fakes
    dunlin-core
)

# Crates this script cannot check, and the reason, printed every run so a green table is
# never mistaken for a full build.
declare -a NOT_CHECKED=(
    "app-ui|gpui's platform backend: needs the Apple SDK (Metal/objc2 via cc) or MSVC"
    "dunlin|the binary; links gpui, cpal and the platform backend"
    "audio-cpal|cpal binds CoreAudio/WASAPI through system headers"
    "dunlin-ffi|UniFFI scaffolding for the mobile targets, not the desktops"
)

# Crates whose own Rust is fine but that cannot be reached from here because a `-sys`
# dependency compiles C against the target OS's headers. They are reported SKIPPED below,
# one line each, so the table can never read as if they had passed.
# "<crate>|<glob of targets it applies to>": the per-OS dependencies this phase
# introduced, checked on their own so the new code behind them is not left unverified
# just because the crate that uses it is blocked by a `-sys` dependency.
declare -a PER_OS_DEPS=(
    "keepawake|*-apple-darwin"
    "keepawake|*-pc-windows-*"
    "keyring|*"
    # phase 12's macOS media-controls backend. It is a dependency of `dunlin`, which
    # cannot be checked at all here (see NOT_CHECKED) because it links gpui's platform
    # backend; checking the crate it actually calls into is the next best thing.
    "souvlaki|*-apple-darwin"
)

declare -a NEEDS_C_TOOLCHAIN=(
    "aws-lc-sys|rustls' crypto provider, via reqwest (tidal-api, app-images, integrations, playback, audio-engine)"
    "libsqlite3-sys|rusqlite \`bundled\` (app-history, app-fakes, dunlin-core)"
)

echo "scripts/check-desktop-targets.sh — cargo check only, no linking, no SDK"
echo

overall=0
for target in "${TARGETS[@]}"; do
    echo "=== $target ==="
    if ! rustc --print target-libdir --target "$target" >/dev/null 2>&1; then
        echo "  SKIPPED: no rust-std for $target in this toolchain."
        echo "  Add it to \`targets\` in flake.nix's rust override (devShell only), or run"
        echo "  \`rustup target add $target\` on a rustup toolchain. Nothing was checked."
        echo
        continue
    fi

    log_dir="$(mktemp -d)"
    failed=0
    passed=0
    skipped=0
    last_failure=""
    for crate in "${CHECKABLE[@]}"; do
        log="$log_dir/$crate.log"
        if cargo check --quiet --target "$target" -p "$crate" >"$log" 2>&1; then
            printf '  %-19s PASS\n' "$crate"
            passed=$((passed + 1))
            continue
        fi
        # A `-sys` crate's build script compiling C for the target is the one failure this
        # host causes rather than finds: there is no macOS SDK and no Windows SDK here, so
        # `windows.h` and `TargetConditionals.h` are simply absent. Those are reported
        # apart from a genuine Rust error and do NOT make the run red — but they are also
        # never counted as checked.
        if grep -qE 'failed to run custom build command for `(aws-lc-sys|libsqlite3-sys)' "$log"; then
            blocker="$(grep -o -m1 -E 'custom build command for `[^`]+' "$log" | sed 's/.*`//')"
            printf '  %-19s SKIPPED  %s needs the target OS C headers\n' "$crate" "$blocker"
            skipped=$((skipped + 1))
            continue
        fi
        first_error="$(grep -m1 -E '^error' "$log" | cut -c1-150)"
        printf '  %-19s FAIL  %s\n' "$crate" "${first_error:-see output below}"
        failed=1
        last_failure="$log"
    done
    echo "  $passed type-checked, $skipped skipped (no C cross-toolchain), \
$((${#CHECKABLE[@]} - passed - skipped)) failed"

    # The per-OS dependencies this phase added. `integrations` itself is skipped above
    # (aws-lc-sys), so without this the macOS/Windows keep-awake backends would not be
    # type-checked at all — and they are the two pieces of brand new per-OS code.
    for dep in "${PER_OS_DEPS[@]}"; do
        name="${dep%%|*}"
        when="${dep#*|}"
        case "$target" in
            $when) ;;
            *) continue ;;
        esac
        log="$log_dir/dep-$name.log"
        if cargo check --quiet --target "$target" -p "$name" >"$log" 2>&1; then
            printf '  (dep) %-13s PASS\n' "$name"
        else
            printf '  (dep) %-13s FAIL  %s\n' "$name" \
                "$(grep -m1 -E '^error' "$log" | cut -c1-120)"
            failed=1
            last_failure="$log"
        fi
    done

    if [ "$failed" -ne 0 ]; then
        echo
        echo "  --- cargo output of the last failing crate ---"
        tail -30 "$last_failure" | sed 's/^/  /'
        overall=1
    fi
    rm -rf "$log_dir"
    echo
done

echo "NOT checked by this script, on any target:"
for entry in "${NOT_CHECKED[@]}"; do
    printf '  %-13s %s\n' "${entry%%|*}" "${entry#*|}"
done
echo
echo "Reported SKIPPED above because a C dependency needs the target OS's headers,"
echo "which this Linux host does not have (both build fine on a Mac with Xcode and on"
echo "Windows with the MSVC build tools):"
for entry in "${NEEDS_C_TOOLCHAIN[@]}"; do
    printf '  %-15s %s\n' "${entry%%|*}" "${entry#*|}"
done
echo
echo "So: a green run above is NOT a macOS or Windows build. The first real build of"
echo "app-ui + dunlin happens on the owner's machine (docs/macos-build.md,"
echo "docs/windows-build.md)."

exit "$overall"
