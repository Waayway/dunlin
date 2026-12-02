# The equalizer: a graphic, parametric EQ

Phase 11 replaced the ten fixed ISO bands with points the owner can move around:
"i dont want 10 bands i want a graphic eq. meaning points to move around and the 3 properties of 1. freq, 2. db +/- 3. Q (the
size of the area around it) and the ability to switch to shelf or lowpass or high pass" (see decision D10 in
`docs/plans/2026-11-29-decisions-log.md`).

## The model (`app-core`)

- `app_core::BandKind` (re-exported from the `eq-design` crate, see below): `Peak`, `LowShelf`, `HighShelf`, `LowPass`,
  `HighPass`.
- `app_core::EqPoint`: `kind`, `frequency_hz` (20 Hz–20 kHz), `gain_db` (±15 dB, ignored by `LowPass`/`HighPass` —
  `BandKind::uses_gain`), `q` (0.1–10), `enabled`. `EqPoint::clamped()` re-applies every field's own range for a hand-edited
  settings file; a non-finite number lands on that field's own neutral default (1 kHz / 0 dB / 1.41) rather than on one end of
  the range, since neither end is "closer" to a NaN.
- `app_core::ParametricEq`: a `Vec<EqPoint>`, 1 to 12 of them. `with_point_added`/`with_point_removed`/`with_point_updated` are
  the settings page's own edits; `clamped()` is the hand-edited-file safety net, including the 1-point floor (an empty list
  becomes one flat point, so the settings page always has at least one handle to show and drag).
- `app_core::EqualizerSettings`: `preset` (`EqPreset`), `custom` (the `ParametricEq` behind `EqPreset::Custom`), `preamp_db`
  (−15 to +6 dB, default 0, independent of the preset — switching presets never moves it), `auto_headroom` (phase 13, default
  `false` — see "Headroom and the limiter" below). `points()` resolves to the preset's points or the custom ones; `is_flat()`
  is true only when every point is flat (or disabled) and the pre-amp is 0 dB — the one case the engine is required to pass
  through bit for bit, whatever `auto_headroom` says (there is nothing for it to attenuate either way).
- `app_core::EqPreset`: `Flat`, `Bass`, `Vocal`, `Acoustic`, `Rock`, `Classical`, `Custom`. Every named preset (Flat included)
  resolves to ten peak points at the old ten-band equalizer's ISO centres (31.5 Hz … 16 kHz) and its shared Q of 1.41 — the
  exact shape a ten-band equalizer always drew, now spelled out as points a listener can also drag off those centres.

## The response curve (`app_core::eq_response`)

`response_db(points, preamp_db, frequency_hz, sample_rate)` is the combined dB response the settings graph draws and the clip
warning is built from. It calls straight into `eq_design::design`/`magnitude_db` — the exact functions `audio_engine` designs
its live filters from — so the curve on screen is the curve that plays, not a second formula that could drift from it.
`peak_boost_db`/`auto_preamp_db` search that response (preamp-free) across a log-spaced sweep plus every point's own frequency,
the same search `audio_engine::equalizer::EqCurve::peak_gain_db` does for its automatic headroom, and are what drive the "may
clip: lower the preamp" warning and its one-click fix.

## The DSP (`eq-design`, `audio-engine`)

`eq-design` is a small, dependency-free crate holding the RBJ "Audio EQ Cookbook" biquad formulas for all five kinds, shared by
`audio_engine` (which turns them into live filters) and `app_core` (which turns them into the graph's response curve) so
neither duplicates the formulas:

- **Peak**: unchanged from the ten-band equalizer — at its centre the magnitude is exactly its own gain.
- **Low/high shelf**: settle at `gain_db` on one side of `frequency_hz` and 0 dB on the other. `q` is read as the cookbook's
  shelf slope `S` rather than a bandwidth ratio — a slope-and-gain combination outside what the cookbook was written for
  (this crate's Q range reaches further than `S` usually does) is clamped to the flattest transition available rather than
  producing NaN.
- **Low/high-pass**: second order, Butterworth (flattest, −3 dB at the cutoff) at `q = 0.707`; gain is not read at all
  (`BandKind::uses_gain` is false for both).

Every kind shares the ten-band equalizer's existing rules: a band at or above ~0.45× the sample rate is dropped rather than
designed (the same Nyquist-degeneracy guard), every coefficient is checked finite before it is handed back, and the automatic
headroom (`EqCurve::peak_gain_db`/`headroom_db`) is measured from the combined response rather than read off any one band's
gain, because two neighbouring boosts overlap.

**Changing the curve while it plays.** A live drag sends a new curve many times a second. `Equalizer::retune` rebuilds only the
coefficients — matched to the existing per-channel chain by position — and leaves every section's running state (its last two
samples in and out) exactly where it was; only a full format change (or no stage built yet) triggers `Equalizer::new`'s fresh
build, which starts every section at silence. The playback worker's `Command::SetEqualizer` handler uses `retune` whenever a
stage already exists for the current output format. This does not remove the small transient a coefficient change itself
causes — only the much larger click a full state reset would add on top of it.

**The pre-amp** (`Command::SetEqualizer { curve, preamp_db, auto_headroom }`) is folded into the same linear multiplier as the
automatic headroom (`Equalizer::combined_scale`), applied once, before the bands. It is not one of the bands, so it still
reaches the sink with a flat curve and no points moved — the worker's bypass gate checks `eq_curve.is_flat() && preamp_db ==
0.0`, not the curve alone (and is unaffected by `auto_headroom`, which only decides whether the *automatic* half of that
multiplier is 1.0 or `EqCurve::headroom_scale`).

## Headroom and the limiter (phase 13)

Owner report, verbatim: "it works perfectly, only it gets quieter when i push eq up." The automatic headroom above is why: it
turned the whole signal down by the curve's own peak boost plus a margin, unconditionally, so pushing any band up also turned
everything else down to make room for it — the opposite of what an equalizer is for.

`EqualizerSettings::auto_headroom` (default `false`, and for any settings file saved before this field existed) makes that
attenuation opt-in. `Equalizer::new`/`Equalizer::retune` take it as a parameter and feed it straight into `combined_scale`:
`true` reproduces the exact pre-phase-13 behaviour (`EqCurve::headroom_scale` applied as before); `false` skips the automatic
half of the multiplier entirely and leaves only the user's own pre-amp, so a boosted band keeps its own gain.

Because a boosted band can then genuinely push a full-scale signal over 0 dBFS, `audio_engine::equalizer::Limiter` runs after
the bands whenever the equalizer stage is active at all (flat curve, no pre-amp: no limiter either, the same bit-exact bypass
as always). It is a lookahead peak limiter — `LOOKAHEAD_MS` (2 ms) of forward visibility, a ceiling at `CEILING_DB` (−0.3
dBFS), an attack that is effectively instant (the lookahead already removed the surprise) and a `RELEASE_MS` (100 ms) one-pole
climb back to unity so the gain cannot ride up and down fast enough to modulate a bass note into distortion. One gain per
frame, not one per channel, so a stereo peak cannot shift the image. A signal that never asks for gain reduction reaches the
far end bit for bit, apart from the constant lookahead delay.

That delay is self-accounting for position/duration: `Worker::write_to_sink`'s `frames_written` only counts frames that have
left the limiter, so a lookahead buffer holding frames back never inflates it the way a sink's own output latency does (which
*is* subtracted). The two places this needed deliberate handling: a seek or a fresh `Load` discards whatever the limiter is
still holding (stale audio from a position that no longer plays, the same reason the resampler is rebuilt there), and a real
end of track (no `QueueNext`-ed next track) flushes it so the last couple of milliseconds are not silently dropped. A gapless
or crossfade boundary does neither — the limiter is a stage on the output, like the equalizer it follows, and keeps running
across it.

The settings page's equalizer section gained one toggle, "Automatic headroom", under the pre-amp row
(`auto_headroom_row.rs`) — off by default, with a one-line explanation of the trade-off. The pre-amp's own "may clip" hint
(`preamp_row.rs`) now reads one of two ways depending on the flag: on, the old "may clip: lower the preamp" warning (the
bands' own headroom is already handled; it is the pre-amp stacked on top that is not); off, "peaks above full scale will be
limited" in muted text rather than `theme.danger`, since the limiter — not the owner — is what is doing the catching.

## Settings-file migration (`app-settings::migrate`)

Version 14. Through v12, `equalizer.custom` was ten whole-dB gains, one per fixed ISO centre, sharing one Q of 1.41.
`upgrade_12_to_13` turns each of the ten numbers into a peak point at that same centre and Q — the identical ten filters the
old file already designed, just spelled out as points — and adds `equalizer.preamp_db` at 0 dB (nothing before v13 had a
pre-amp to carry over). The six named presets needed no data migration (`EqPreset::points` already resolves them to the same
ten centres); only the version bump rides along with their new shape. See `migrate.rs`'s own test
`a_v12_equalizer_curve_migrates_to_the_same_ten_filters_as_points`, which loads a real pre-phase-11 file. v14 adds
`equalizer.auto_headroom`, purely additive (`false` from `Default` for any older file, including a v13 one) — no
`upgrade_13_to_14` step, only the version bump.

## The settings page (`app-ui`, `crates/app-ui/src/pages/settings/equalizer/`)

A log-frequency (20 Hz–20 kHz), ±15 dB canvas with one round, numbered, coloured handle per point:

- **Drag** a handle: frequency (x) and gain (y).
- **Shift-drag, or the mouse wheel over a handle**: its Q. The selected point's -3 dB bandwidth is shown as a faint shaded
  region around it (`axis::q_bandwidth_octaves`, the standard `2·asinh(1/2Q)/ln2` relationship — at `Q = 1.41` this comes out
  to almost exactly the one octave the ten-band equalizer's own spacing relied on).
- **Double-click empty space**: adds a peak point there.
- **Right-click a point, or Delete/Backspace while it is selected**: removes it (refused below one point).
- **Arrow keys** (Shift = a bigger step) nudge the selected point's frequency/gain; the panel's own −/+ steppers do the same
  for frequency (one semitone, `2^(1/12)`, since the axis itself is logarithmic), gain (0.5 dB) and Q (×1.1, also
  logarithmic — Q spans a 100× range).

Below the graph, the selected point's exact fields: type (a five-way segmented control), frequency, gain (shown as "ignored by
Low-pass"/"ignored by High-pass" when the kind does not read it), Q, an enabled toggle and Remove. The preset row keeps its
seven pills and adds a **Reset** button, which goes further than picking Flat: Flat keeps the drawn curve and the pre-amp
underneath for an A/B comparison, Reset throws both away. The pre-amp has its own −/value/+ row with the bands' own peak boost
shown underneath it (with a one-click **Auto preamp**) and, under that, the "Automatic headroom" toggle — see "Headroom and
the limiter" below for what each says and why.

`axis.rs` holds the pure, unit-tested maths — frequency↔x, dB↔y (both log/linear 0.0..=1.0 fractions of the canvas,
independent of gpui) and the nearest-handle hit test shared by click-to-select, drag, right-click-remove and the Q wheel.
`graph.rs` is the gpui wiring: a `canvas` paints the filled, lightly-shaded response curve (sampled with the same
`app_core::response_db`/`log_spaced_hz` the clip warning uses) and the gridlines; the handles themselves are plain positioned
`div`s, the same technique the seek bar's and volume slider's knobs already use. Selection and drag state are session-only
(`eq_editor_state.rs`); the settings mutations go through `equalizer_action.rs`, which also holds the step sizes above.

## Out of scope for phase 11

- Android UI for the equalizer. The shared model (`app-core`) is ready for it — `check-core-deps.sh`/`check-android-core.sh`
  cover `app-core` and `audio-engine`, which now includes `eq-design` — but `apps/android/` is untouched.
- Per-device or per-track equalizer profiles.
- Importing AutoEQ or Wavelet correction files. A reasonable follow-up: both are lists of peak/shelf points at a frequency,
  gain and Q, which is exactly `ParametricEq`'s own shape — an importer would mostly be a text parser.
