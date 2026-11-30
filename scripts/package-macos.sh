#!/usr/bin/env bash
# Builds Dunlin.app on a Mac. RUN THIS ON THE OWNER'S MAC — it has never been executed on
# the Linux build host, which has no Xcode, no codesign and no iconutil.
#
#   ./scripts/package-macos.sh              # host architecture only
#   ./scripts/package-macos.sh --universal  # arm64 + x86_64 joined with lipo
#   ./scripts/package-macos.sh --dmg        # also make a .dmg instead of just the .zip
#   ./scripts/package-macos.sh --dry-run    # print the plan, build nothing
#
# --dry-run is how this script is exercised on the Linux build host: it prints the
# version, the bundle id, the targets and every file it would write, and stops. Without
# it the first preflight check refuses to run anywhere but macOS.
#
# Output in target/macos/: Dunlin.app, Dunlin-<version>-<arch>.zip (and .dmg with --dmg).
#
# The signature is ad-hoc (`codesign -s -`), which is free and needs no Apple developer
# account. An ad-hoc signed app still trips Gatekeeper on first open; the script prints the
# two ways round that. Notarisation needs a paid account and is a later, optional step —
# see "Notarisation" at the bottom of docs/macos-build.md.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

universal=0
make_dmg=0
dry_run=0
for arg in "$@"; do
    case "$arg" in
        --universal) universal=1 ;;
        --dmg) make_dmg=1 ;;
        --dry-run) dry_run=1 ;;
        -h | --help)
            sed -n '2,20p' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        *)
            echo "unknown flag $arg (want --universal, --dmg, --dry-run)" >&2
            exit 2
            ;;
    esac
done

# ---------------------------------------------------------------- preflight

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

if [ "$(uname -s)" != "Darwin" ]; then
    if [ "$dry_run" -eq 0 ]; then
        fail "this script only runs on macOS (uname says $(uname -s)). \
Use --dry-run to see what it would do."
    fi
    echo "DRY RUN on $(uname -s): the macOS tools below are not checked and nothing is built."
fi

if [ "$dry_run" -eq 0 ]; then
    xcode-select -p >/dev/null 2>&1 ||
        fail "the Xcode command line tools are missing: run \`xcode-select --install\`"
    command -v cargo >/dev/null 2>&1 ||
        fail "cargo is not on PATH: install rustup from https://rustup.rs"
    command -v codesign >/dev/null 2>&1 || fail "codesign is missing (reinstall the CLT)"
fi

host_arch="$(uname -m)"
case "$host_arch" in
    arm64) host_target="aarch64-apple-darwin" ;;
    x86_64) host_target="x86_64-apple-darwin" ;;
    *) fail "unexpected architecture $host_arch" ;;
esac

targets=("$host_target")
if [ "$universal" -eq 1 ]; then
    targets=(aarch64-apple-darwin x86_64-apple-darwin)
    [ "$dry_run" -eq 1 ] || command -v lipo >/dev/null 2>&1 ||
        fail "lipo is missing (reinstall the CLT)"
fi

if [ "$dry_run" -eq 1 ]; then
    :
elif command -v rustup >/dev/null 2>&1; then
    installed="$(rustup target list --installed)"
    for target in "${targets[@]}"; do
        if ! printf '%s\n' "$installed" | grep -qx "$target"; then
            echo "installing the $target standard library"
            rustup target add "$target"
        fi
    done
else
    echo "note: no rustup; assuming the toolchain already has ${targets[*]}"
fi

# Version and identifier come from the sources, never retyped here: `brand.rs` is where
# the bundle id lives and Cargo.toml is where the version does.
version="$(
    cargo metadata --no-deps --format-version 1 |
        sed -n 's/.*"name":"dunlin","version":"\([^"]*\)".*/\1/p' | head -1
)"
[ -n "$version" ] || version="0.0.0"
bundle_id="$(
    sed -n 's/^pub const BUNDLE_ID: &str = "\(.*\)";$/\1/p' crates/app-ui/src/brand.rs
)"
[ -n "$bundle_id" ] || fail "could not read BUNDLE_ID from crates/app-ui/src/brand.rs"

echo "Dunlin $version · $bundle_id · targets: ${targets[*]}"

if [ "$dry_run" -eq 1 ]; then
    cat <<PLAN

Would build:
  cargo build --release -p dunlin --target <each of: ${targets[*]}>
Would write:
  target/macos/Dunlin.app/Contents/MacOS/dunlin
  target/macos/Dunlin.app/Contents/Resources/Dunlin.icns   (scripts/render-icons.sh + iconutil)
  target/macos/Dunlin.app/Contents/Info.plist
      CFBundleIdentifier         $bundle_id
      CFBundleShortVersionString $version
      LSApplicationCategoryType  public.app-category.music
      LSMinimumSystemVersion     11.0
      NSHighResolutionCapable    true
  target/macos/Dunlin-$version-<arch>.zip$([ "$make_dmg" -eq 1 ] && printf '\n  target/macos/Dunlin-%s-<arch>.dmg' "$version")
Would run:
  codesign --force --deep -s -   (ad-hoc; no Apple developer account needed)

Nothing was built. Run without --dry-run on a Mac.
PLAN
    exit 0
fi

# ---------------------------------------------------------------- build

for target in "${targets[@]}"; do
    echo "==> cargo build --release -p dunlin --target $target"
    cargo build --release -p dunlin --target "$target"
done

out="target/macos"
app="$out/Dunlin.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"

if [ "${#targets[@]}" -gt 1 ]; then
    echo "==> lipo -create"
    lipo -create -output "$app/Contents/MacOS/dunlin" \
        "target/aarch64-apple-darwin/release/dunlin" \
        "target/x86_64-apple-darwin/release/dunlin"
    arch_label="universal"
else
    cp "target/${targets[0]}/release/dunlin" "$app/Contents/MacOS/dunlin"
    arch_label="$host_arch"
fi
chmod +x "$app/Contents/MacOS/dunlin"

# ---------------------------------------------------------------- icon

./scripts/render-icons.sh
if [ -f assets/icons/Dunlin.icns ]; then
    cp assets/icons/Dunlin.icns "$app/Contents/Resources/Dunlin.icns"
else
    fail "assets/icons/Dunlin.icns was not produced — is iconutil on PATH?"
fi

# ---------------------------------------------------------------- Info.plist

# LSMinimumSystemVersion 11.0: the oldest macOS with arm64 support, which is also the
# floor gpui's Metal backend assumes. Raise it only if the owner's build says so.
cat >"$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>Dunlin</string>
    <key>CFBundleDisplayName</key><string>Dunlin</string>
    <key>CFBundleIdentifier</key><string>${bundle_id}</string>
    <key>CFBundleExecutable</key><string>dunlin</string>
    <key>CFBundleIconFile</key><string>Dunlin</string>
    <key>CFBundleShortVersionString</key><string>${version}</string>
    <key>CFBundleVersion</key><string>${version}</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.music</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <!-- No microphone, camera, location or contacts usage: Dunlin asks for none of them. -->
    <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
    <key>NSHumanReadableCopyright</key>
    <string>Apache-2.0. Unofficial third-party client; not affiliated with TIDAL.</string>
</dict>
</plist>
PLIST

# ---------------------------------------------------------------- sign

echo "==> codesign (ad-hoc)"
codesign --force --deep -s - "$app"
codesign --verify --verbose=2 "$app" || fail "the ad-hoc signature did not verify"

# ---------------------------------------------------------------- archive

zip_name="Dunlin-${version}-${arch_label}.zip"
(cd "$out" && rm -f "$zip_name" && ditto -c -k --keepParent Dunlin.app "$zip_name")
echo "==> $out/$zip_name"

if [ "$make_dmg" -eq 1 ]; then
    dmg_name="Dunlin-${version}-${arch_label}.dmg"
    rm -f "$out/$dmg_name"
    staging="$(mktemp -d)"
    cp -R "$app" "$staging/"
    ln -s /Applications "$staging/Applications"
    hdiutil create -volname "Dunlin $version" -srcfolder "$staging" -ov -format UDZO \
        "$out/$dmg_name" >/dev/null
    rm -rf "$staging"
    echo "==> $out/$dmg_name"
fi

cat <<'NOTE'

Built. Because this is an ad-hoc signature and not a notarised one, macOS will refuse the
first launch with "Dunlin cannot be opened because the developer cannot be verified".
Two ways past it, both normal for a self-built app:

  * Right-click (or Control-click) Dunlin.app in Finder and choose Open, then Open again.
  * Or, from a terminal:  xattr -dr com.apple.quarantine /Applications/Dunlin.app

Try the fakes first — no account, no network:

  ./target/macos/Dunlin.app/Contents/MacOS/dunlin --fake

Then run it from Finder and sign in. docs/macos-build.md has the checklist of what to test
and what to send back.
NOTE
