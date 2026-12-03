#!/usr/bin/env bash
# Renders assets/icons/dunlin.svg and assets/icons/dunlin-macos.svg into every size the
# three desktops ask for.
#
# The two SVGs are the only committed artwork; everything this writes is generated and
# gitignored (and *.png is gitignored repo-wide anyway). Run it before packaging:
#
#   direnv exec . scripts/render-icons.sh          # Linux/dev host
#   ./scripts/render-icons.sh                      # the owner's Mac, with `brew install imagemagick`
#
# Outputs under assets/icons/:
#   png/dunlin-<n>.png         full-bleed icon: Linux hicolor sizes and the Windows source bitmaps
#   Dunlin.ico                 Windows, multi-resolution, from the full-bleed icon
#   png/dunlin-macos-<n>.png   macOS inset icon, intermediate sizes for the iconset
#   Dunlin.iconset/            macOS, from the inset icon; `iconutil -c icns` turns it into Dunlin.icns
#   Dunlin.icns                macOS, only when `iconutil` exists (i.e. on a Mac)
#
# `iconutil` is an Apple tool and does not exist on Linux, which is why this script writes
# the .iconset directory everywhere and only converts it where it can.
#
# Both SVGs are plain geometry (no <mask>), so any conformant SVG renderer draws them
# correctly. On this devShell, `magick -list format | grep -i svg` and `-list delegate`
# show ImageMagick's own SVG format is backed by librsvg (RSVG), not its internal MSVG
# renderer, so `magick` alone is enough here and there is no need for a separate
# rsvg-convert call.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
svg="$root/assets/icons/dunlin.svg"
svg_macos="$root/assets/icons/dunlin-macos.svg"
out="$root/assets/icons"

for f in "$svg" "$svg_macos"; do
    if [ ! -f "$f" ]; then
        echo "FAIL: no $f" >&2
        exit 1
    fi
done

# ImageMagick 7 is `magick`; 6 is `convert`. The devShell has 7.
if command -v magick >/dev/null 2>&1; then
    im=(magick)
elif command -v convert >/dev/null 2>&1; then
    im=(convert)
else
    echo "FAIL: ImageMagick is not installed (macOS: brew install imagemagick)" >&2
    exit 1
fi

render() { # render <source svg> <size> <destination>
    "${im[@]}" -background none -density 384 "$1" -resize "${2}x${2}" "$3"
}

# 16..1024: the union of the Linux hicolor sizes, the .ico sizes and the iconset sizes.
sizes=(16 20 24 32 40 48 64 72 96 128 144 152 192 256 384 512 1024)
# The pixel sizes the iconset actually needs (logical size at 1x and 2x).
macos_sizes=(16 32 64 128 256 512 1024)

rm -rf "$out/png" "$out/Dunlin.iconset"
mkdir -p "$out/png" "$out/Dunlin.iconset"

echo "rendering $(basename "$svg") with ${im[*]}"
for size in "${sizes[@]}"; do
    render "$svg" "$size" "$out/png/dunlin-$size.png"
    printf '  %4sx%-4s png/dunlin-%s.png\n' "$size" "$size" "$size"
done

echo "rendering $(basename "$svg_macos") with ${im[*]}"
for size in "${macos_sizes[@]}"; do
    render "$svg_macos" "$size" "$out/png/dunlin-macos-$size.png"
    printf '  %4sx%-4s png/dunlin-macos-%s.png\n' "$size" "$size" "$size"
done

# Windows .ico. Explorer picks the best of the embedded sizes; 256 is the largest it reads.
"${im[@]}" "$out/png/dunlin-16.png" "$out/png/dunlin-24.png" "$out/png/dunlin-32.png" \
    "$out/png/dunlin-48.png" "$out/png/dunlin-64.png" "$out/png/dunlin-128.png" \
    "$out/png/dunlin-256.png" "$out/Dunlin.ico"
echo "  Dunlin.ico (16,24,32,48,64,128,256)"

# macOS .iconset: Apple's exact file names, each logical size at 1x and 2x, from the inset icon.
for pair in "16 16" "16 32" "32 32" "32 64" "128 128" "128 256" "256 256" "256 512" "512 512" "512 1024"; do
    read -r logical pixels <<<"$pair"
    if [ "$pixels" = "$logical" ]; then
        name="icon_${logical}x${logical}.png"
    else
        name="icon_${logical}x${logical}@2x.png"
    fi
    cp "$out/png/dunlin-macos-$pixels.png" "$out/Dunlin.iconset/$name"
done
echo "  Dunlin.iconset/ (10 files, from dunlin-macos.svg)"

if command -v iconutil >/dev/null 2>&1; then
    iconutil -c icns "$out/Dunlin.iconset" -o "$out/Dunlin.icns"
    echo "  Dunlin.icns"
else
    echo "  Dunlin.icns SKIPPED: iconutil is macOS-only; run this script on the Mac"
fi

echo "OK: icons in $out"
