#!/usr/bin/env bash
# Checks that a context-menu screenshot's last row of text stays clear of the window
# edges: the bottom and right `margin`-px strips of the image must contain no pixel of
# the theme's text colour. Row text is drawn right up to wherever it is actually clipped,
# so if the last row ran off the window, antialiased text pixels would show up inside
# that strip; finding none proves every row (including the last) sits fully inside the
# margin, not just that *something* stops before the edge.
#
# An earlier version of this script checked for the menu's *border* colour instead. That
# produced a false "FAIL" on every screenshot: the border colour (e.g. #686868) is the
# theme's generic border token, shared by the horizontal divider above the player bar,
# which spans the full window width and crosses the rightmost margin column on its own,
# regardless of where the context menu is. A border-colour hit there says nothing about
# menu clipping. Text colour does not have that problem — nothing else in the checked
# strip is ever drawn in the theme's text colour unless a row's text reaches it.
#
# Usage: scripts/check-menu-margin.sh <image.png> <margin-px> <text-hex-no-#>
# Exit 0 and "OK: ..." if clear, exit 1 and "FAIL: ..." (one line per failing edge) if not.
#
# Must run inside the devShell (direnv exec . scripts/check-menu-margin.sh ...).
set -euo pipefail

image="${1:?usage: check-menu-margin.sh <image.png> <margin-px> <text-hex-no-#>}"
margin="${2:?usage: check-menu-margin.sh <image.png> <margin-px> <text-hex-no-#>}"
text_hex="${3:?usage: check-menu-margin.sh <image.png> <margin-px> <text-hex-no-#>}"

width=$(magick identify -format "%w" "$image")
height=$(magick identify -format "%h" "$image")

bottom_colors=$(magick "$image" -crop "${width}x${margin}+0+$((height - margin))" +repage -unique-colors txt:-)
right_colors=$(magick "$image" -crop "${margin}x${height}+$((width - margin))+0" +repage -unique-colors txt:-)

fail=0
if echo "$bottom_colors" | grep -qi "#${text_hex}"; then
  echo "FAIL: bottom ${margin}px strip of $image contains the menu text colour #${text_hex} -- a row is clipped"
  fail=1
fi
if echo "$right_colors" | grep -qi "#${text_hex}"; then
  echo "FAIL: right ${margin}px strip of $image contains the menu text colour #${text_hex} -- a row is clipped"
  fail=1
fi
if [ "$fail" -eq 0 ]; then
  echo "OK: $image -- no menu text colour (#${text_hex}) in the bottom/right ${margin}px margin, so no row is clipped"
fi
exit $fail
