# Logo and icons: implementation (phase 20b)

How the ring-and-hook mark in `docs/design/README.md` "Logo" became the files the repo actually ships and builds
from, why those files are plain geometry instead of the design's SVG `<mask>`, and how to regenerate every size.

## The problem and the fix

`docs/design/logo/final/*.svg` draws the gap between neck and bowl, and the eye, by masking a solid neck shape with
an SVG `<mask>` (a white rect, a black ring stroke, a black eye disc). That mask renders correctly through
`rsvg-convert`/librsvg, but ImageMagick's own internal SVG engine and Android `VectorDrawable`s do not support
`<mask>` at all, so any file actually consumed by `scripts/render-icons.sh` or ported into Android `pathData` has to
carry the same shape as plain path geometry.

The neck path only ever gets within 172 units (its left edge, at the gap's height) of the bowl's centre `(384,
664)`, and the mask's ring inner edge sits at radius 132 — inside that — so the inner edge of the ring never
intersects the neck. That means the "ring cut" is equivalent, for this one shape, to subtracting a plain **disc** of
the ring's outer radius, 248. Where that disc's boundary crosses the neck's two vertical edges:

- left edge `x=556`: `(x-384)^2+(y-664)^2=248^2` → `y ≈ 485.3383`
- right edge `x=624`: → `y ≈ 601.5180`

so the neck's old bottom (`L 624 700 Z` back to `M 556 700`) becomes an arc of that circle between the two points:
`L 624 601.518 A 248 248 0 0 0 556 485.3383 Z` (large-arc 0, sweep 0 — verified by rendering, see below, not assumed
from the flag alone). The eye is a second subpath, a 15-radius circle at `(602, 299)`, removed with
`fill-rule="evenodd"` instead of the mask's black disc. The bowl ring itself was never masked (it is a plain stroked
circle in every file already) and is unchanged.

## Which files the repo ships from

| Use | File | Geometry |
|---|---|---|
| Linux PNGs, Windows `.ico`, web | `assets/icons/dunlin.svg` | plain |
| macOS `.iconset`/`.icns` | `assets/icons/dunlin-macos.svg` | plain |
| Single-colour mark (≤24 px, `currentColor`) | `docs/design/logo/final/mark-mono.svg` | plain |
| Lockups (mark + wordmark) | `docs/design/logo/final/lockup-on-{dark,light}.svg` | plain |
| Wordmark alone | `docs/design/logo/final/wordmark.svg` | always plain (outlined text, no mask) |
| Android adaptive icon | `apps/android/app/src/main/res/{mipmap,drawable}/ic_launcher_*.xml` | plain, ported from the design SVG's own transform |

Left as masked, on purpose, because nothing renders them outside `rsvg-convert`/a browser: `docs/design/logo/final/
app-icon.svg`, `app-icon-macos.svg` (now reference-only — `assets/icons/dunlin{,-macos}.svg` are the files that
actually get rendered), `android/ic_launcher_*.svg` (the design spec the VectorDrawables were ported from), and
`mark-dark.svg`/`mark-light.svg` (two-colour mark on its own; not in this phase's brief and nothing consumes them
today — if a future phase renders one through ImageMagick or a VectorDrawable, apply the same fix).

## Proof of equivalence

Every plain-geometry file was rendered at 1024 px with `rsvg-convert` (`nix shell nixpkgs#librsvg -c rsvg-convert`,
which renders `<mask>` correctly) next to its masked original at the same commit, and compared with
`magick compare -metric AE -fuzz 2%` (target: under 0.5% of the 1,048,576 pixels, i.e. under ~5243 differing
pixels):

| File | Reference | Differing pixels | % |
|---|---|---|---|
| `assets/icons/dunlin.svg` | `logo/final/app-icon.svg` | 0.83 | 0.00008% |
| `assets/icons/dunlin-macos.svg` | `logo/final/app-icon-macos.svg` | 0.53 | 0.00005% |
| `logo/final/mark-mono.svg` | its own prior (masked) revision | 1.10 | 0.0001% |
| `logo/final/lockup-on-dark.svg` | its own prior (masked) revision | 5.17 | 0.0005% |
| `logo/final/lockup-on-light.svg` | its own prior (masked) revision | 1.42 | 0.0001% |
| Android `ic_launcher_foreground.xml` | `logo/final/android/ic_launcher_foreground.svg` | 0.97 | 0.00009% |
| Android `ic_launcher_monochrome.xml` | `logo/final/android/ic_launcher_monochrome.svg` | 0.28 | 0.00003% |

All of it is anti-aliasing noise at the arc/line junction, not a shape mismatch (looked at every pair and the diff
images side by side). The Android row was produced by a throwaway script that reads a `VectorDrawable`'s nested
`<group translateX/Y|scaleX/Y>` and `<path android:pathData>` back into an equivalent standalone SVG (VectorDrawable
path syntax is the same grammar as SVG path data) and rendering that with `rsvg-convert`; it proves the geometry is
right, not that Android's own renderer draws it the same way — nobody has looked at this on a device or emulator.

## Regenerating every size

```sh
direnv exec . scripts/render-icons.sh   # Linux/dev host
./scripts/render-icons.sh               # macOS, with brew install imagemagick
```

Reads `assets/icons/dunlin.svg` (full-bleed) and `assets/icons/dunlin-macos.svg` (824 px inset) and writes, all
under `assets/icons/`, **none of it committed** (`.gitignore`: `*.png`, `png/`, `Dunlin.ico`, `Dunlin.icns`,
`Dunlin.iconset/`):

- `png/dunlin-<16..1024>.png` — the full-bleed icon, Linux hicolor sizes and the Windows source bitmaps
- `png/dunlin-macos-<16,32,64,128,256,512,1024>.png` — the inset icon, intermediate sizes for the iconset
- `Dunlin.ico` — Windows, from the full-bleed PNGs (16, 24, 32, 48, 64, 128, 256)
- `Dunlin.iconset/` — macOS, from the inset PNGs, Apple's 1x/2x naming
- `Dunlin.icns` — macOS only, when `iconutil` exists (run the script on a Mac)

On this devShell, `magick -list format | grep -i svg` shows ImageMagick's own `SVG` format is backed by librsvg
(`SVG rw+ Scalable Vector Graphics (RSVG 2.63.0)`, not the internal `MSVG` engine), and step 1's AE comparison of
`magick`'s own render against `rsvg-convert`'s on the still-masked `app-icon.svg` matched to within ~1 part in a
million — so `render-icons.sh` keeps using `magick` directly; there is no `rsvg-convert` fallback in the script.
Homebrew's ImageMagick on the owner's Mac has not been checked and may be built differently; if `render-icons.sh`
ever produces a wrong-looking PNG there, check `magick -list format | grep -i svg` on that machine first.

The Android adaptive icon is **not** regenerated by a script: `ic_launcher_foreground.xml` and
`ic_launcher_monochrome.xml` are hand-ported `VectorDrawable`s (see the table above), checked once against the
design SVGs as described above. Changing the mark means re-deriving both files by hand (or writing an SVG-to-
VectorDrawable path converter, which does not exist in this repo) and re-running the equivalence check.

## What the small sizes actually look like

Rendered `assets/icons/png/dunlin-{16,24,32,48,64}.png` at native size (nearest-neighbour zoom, no smoothing added)
on both a dark (`#101214`) and a light (`#f6f3ed`) background:

- **The eye is lost at every size up to and including 48 px** — not just "24 px and below" as the style guide
  guesses. It only reads as a dot from 64 px.
- **The bill is a thin diagonal smear at 16 px**, recognisable but not crisp through 24–48 px, and only reads as a
  confident hooked stroke from 64 px up.
- **The bowl (the rust ring) is the one element that reads clearly at every size down to 16 px** — it is the
  strongest anchor of the mark at small sizes, which matches the style guide's advice to lean on `mark-mono.svg`
  (single colour, no two-tone subtlety to lose) at 24 px and under.
- The full-bleed tile's own rounded-square slate background gives it contrast on both a dark and a light host
  background (taskbars, docks), since the tile colour travels with the icon; nothing further was needed there.

## Decisions taken where the brief was silent

- **Kept `logo/final/app-icon.svg` and `app-icon-macos.svg` masked**, rather than deleting them once
  `assets/icons/dunlin{,-macos}.svg` existed: the acceptance check ("every new SVG renders within tolerance of its
  masked reference") needs a masked reference to render against, and keeping it as a committed file is more durable
  than relying on `git show` of a prior revision.
- **Only fixed the single-colour mark and the two lockups**, per the brief's explicit list — `mark-dark.svg` and
  `mark-light.svg` are untouched and still masked. Nothing renders them today; said so above so whoever wires them
  up next (phase 20c's sidebar lockup is the likely candidate) knows to check.
- **No `.desktop` entry or Nix-packaged icon exists to repoint.** Grepped `flake.nix`, every `*.nix` file, and
  `scripts/package-{macos,windows}.sh` for `icon` — the macOS and Windows packaging scripts already call
  `render-icons.sh` and consume `Dunlin.icns`/`Dunlin.ico` by path, which needed no change since those filenames
  didn't move. Added nothing.
- **`docs/macos-build.md`'s Dock-icon QA line** no longer says "the shorebird" (the old illustrated bird) — now "the
  rust ring and cream mark on slate". `docs/windows-build.md` doesn't describe the icon's appearance anywhere, only
  its packaging mechanics, so it was left alone.
