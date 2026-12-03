# Manrope (static instances)

Manrope by Mikhail Sharanda, SIL Open Font License 1.1 (see `OFL.txt`). Upstream: https://github.com/sharanda/manrope
(`google/fonts` `ofl/manrope`). These are static instances cut from the variable `Manrope[wght].ttf` with fontTools
(`instantiateVariableFont`, names set by hand: Regular 400 and Bold 700 share the family "Manrope"; SemiBold 600 and
ExtraBold 800 are their own style-linked families with typographic family "Manrope").

- Used for the interface: Regular 400, SemiBold 600, Bold 700.
- ExtraBold 800 is only the source for the outlined wordmark (`docs/design/logo/final/wordmark.svg`); the app does not load it.
- Each file covers Latin, Latin Extended, Cyrillic, Greek and Vietnamese, and keeps the `tnum` (tabular figures) feature.
  Manrope's default digits are PROPORTIONAL: numbers that must line up (durations, row numbers, counts, dB) need `tnum` on.
- Chinese, Japanese, Korean, Arabic, Hebrew, Thai and Devanagari are not covered: the system font fallback draws them.
