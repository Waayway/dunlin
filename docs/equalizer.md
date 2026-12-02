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

Version 15. Through v12, `equalizer.custom` was ten whole-dB gains, one per fixed ISO centre, sharing one Q of 1.41.
`upgrade_12_to_13` turns each of the ten numbers into a peak point at that same centre and Q — the identical ten filters the
old file already designed, just spelled out as points — and adds `equalizer.preamp_db` at 0 dB (nothing before v13 had a
pre-amp to carry over). The six named presets needed no data migration (`EqPreset::points` already resolves them to the same
ten centres); only the version bump rides along with their new shape. See `migrate.rs`'s own test
`a_v12_equalizer_curve_migrates_to_the_same_ten_filters_as_points`, which loads a real pre-phase-11 file. v14 adds
`equalizer.auto_headroom`, purely additive (`false` from `Default` for any older file, including a v13 one) — no
`upgrade_13_to_14` step, only the version bump. v15 adds `output_equalizers` (phase 16, below): also purely additive —
an older file gets the empty map and every output keeps playing the default exactly as it did — so there is no
`upgrade_14_to_15` either. See `migrate.rs`'s `a_real_v14_file_loads_with_no_output_profiles_and_keeps_everything_else`.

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

## A profile per output (phase 16)

Owner report, verbatim: "also build the android eq screen. and link the eq to an output. because i want to eq the car but
not my headphones the same way." This phase is the "link the eq to an output" half plus the shared API the Android screen
(a later worker) needs; the screen itself is out of scope here.

**The model (`app-core`).** `EqualizerSettings` itself is unchanged — `Settings::equalizer` stays *the default profile*,
exactly what every install before this phase had. New, alongside it:

- `app_core::OutputKey`: an opaque, stable id — the desktop's resolved device name (never the literal "default"; see
  `AudioSink::output_name` below) or, on Android, a string Kotlin builds from the `AudioManager` route
  (`"bluetooth:<name>"`/`"usb:<name>"`/`"wired"`/`"speaker"`).
- `app_core::OutputKind` (`Speaker`/`Wired`/`Bluetooth`/`Usb`/`Car`/`Other`, `#[serde(other)]` on `Other`) and
  `app_core::OutputInfo { key, label, kind }` — what a host reports about the output in use right now; not persisted.
- `app_core::OutputEq { label, kind, settings, created_order }` — what *is* persisted per output, in
  `Settings::output_equalizers: BTreeMap<OutputKey, OutputEq>` (settings version 15, purely additive: an older file's map
  is empty, so every output keeps playing the default exactly as it did). `created_order` is a monotonic counter (this
  crate has no clock), used only to pick which profile `Settings::set_output_profile` drops once the map reaches
  `app_core::MAX_OUTPUT_PROFILES` (32) — an approximation of "oldest-unused" rather than the real thing, since tracking
  actual last-use would mean mutating the map on every resolve.
- `app_core::active_equalizer(default, map, current_output) -> &EqualizerSettings`: that output's own profile if it has
  one, else `default`. `app_core::EqEditTarget { Default, Output(OutputKey) }` is the same resolution for *what an editor
  shows*, with `EqEditTarget::initial()` choosing "This output" over "Default" exactly when the current output already has
  a profile.

**Knowing the current output.** `audio_engine::sink::AudioSink::output_name(&self) -> Option<String>` (default `None`);
`audio_cpal::CpalSink` resolves through the same device lookup it already uses, so `None` (the system default) still
answers with the real device's name. The engine worker emits `EngineEvent::OutputChanged { name }` once per actual change
— after every successful sink open and after a `SetDevice` — deduped so a sink that keeps reporting the same name
(the common case) fires it once. `app_core::PlayerState.current_output: Option<OutputInfo>` carries it; a host that knows
better than a device name (Android, via `AudioManager`) calls `Player::set_output_hint(Option<OutputInfo>)` instead, which
the engine's own event never overwrites with `None` (a sink with nothing to report simply never changes the field).

**Applying it live.** `app_core::PlayerSettings::set_equalizer_profiles(default, output_equalizers)` replaces the old
single-curve `set_equalizer`: the *resolution* now lives in `playback::EnginePlayer`, not the caller, so Android gets it
for free. `EnginePlayer` keeps the live default+map in `EqProfilesCell`, resolves `active_equalizer` against whichever
output is current, and sends only `Command::SetEqualizer` — the existing lightweight, no-reopen path `retune` already
used for a settings-page drag. The same resolve happens from two places, both ending in that one send: the event
thread's `EngineEvent::OutputChanged` handler (a live output change) and `set_equalizer_profiles`/`set_output_hint`
themselves (a settings or hint change) — so switching to a car system with its own profile mid-track retunes within the
next buffers, with no click and no dropped audio.

**The desktop settings page** (`pages/settings/equalizer/`) no longer reads `settings.equalizer` directly: every control
reads/writes whichever profile `EqEditorState.edit_target` names, through `Settings::target_equalizer`/
`set_target_equalizer`. Above the preset row: an "Output: \<label\> (\<kind\>)" line, an "Editing: Default | This output"
selector, and a toggle — "Use a separate EQ for \<output\>" (`Settings::create_output_profile`, a copy of the default at
the moment it is created) or "Use the default EQ for \<output\>" (`Settings::remove_output_profile`, immediate, no
confirmation — the same one-click removal the block lists already use). Editing Default while the current output has its
own profile shows a one-line note that the output's own EQ is what is actually playing. A no-longer-connected output can
still be dropped from "Outputs with their own EQ", a list at the foot of the section (`outputs_list.rs`).

**The shared API for Android** (`dunlin-core::dto`/`ops/equalizer.rs`, restated for UniFFI in `dunlin-ffi`): `EqPoint`,
`EqualizerSettings` (its custom curve flattened to a plain `Vec<EqPoint>`), `OutputInfo`, `OutputProfile`, `EqEditTarget` as
plain records/enums, and `Core` methods mirroring the desktop resolution one-for-one — `effective_equalizer`,
`default_equalizer`, `output_profiles` (doubles as "the editable targets": `Default` is always one, every other target is
exactly one entry here), `target_equalizer`, `set_target_equalizer`, `create_output_profile`, `remove_output_profile`,
`set_active_output` (sync, mirrors `Player::set_output_hint` — live state, nothing to persist), `eq_response_curve`,
`eq_peak_boost_db`, `eq_auto_preamp_db`. Kotlin's `Backend` interface gained the matching eleven members with a working
`FakeBackend` (in-memory, the same create/remove/resolve semantics) and a `RustBackend` pass-through
(`backend/rust/EqualizerMapping.kt`) — minimal on purpose, since a later worker builds the actual screen on this surface.

## The Android screen (phase 18)

The other half of the owner's request, built on the surface above. `apps/android/app/src/main/kotlin/com/vanwaaij/dunlin/
ui/screens/equalizer/`, reached from Settings → Equalizer and from a Tune button in Now Playing's control row; the full
account of the Android side (and what the owner has to check on the phone) is in `apps/android/README.md`'s "The
equalizer, and a curve per output".

**The same graph, through a finger.** `EqAxis.kt` is the Kotlin twin of `axis.rs`, function for function — frequency↔x,
dB↔y, the Q and gain slider fractions with the same 0 dB detent, `qBandwidthOctaves`, and the nearest-handle and
nearest-by-x hit tests — so a frequency sits in the same place on both screens and `EqAxisTest` is the desktop's own test
list. `EqGraph.kt` is the only file that turns a fraction into a pixel. The curve it fills is `Backend.eqResponseCurve`,
i.e. `app_core::response_db`, so what is drawn is what plays; a low/high-pass handle is read *off that curve* at its
cutoff rather than from `gain_db`, which is `point_handle_db`'s answer without designing the filter a second time.

Four gestures replace the desktop's pointer vocabulary: drag a handle (frequency and gain); drag the *curve*, which grabs
the nearest point by frequency (the desktop's curve-grab, which matters more with a thumb than with a mouse); double-tap a
handle to flatten it; long-press empty space to add a point, with a visible "Add point" button beside the graph because a
long-press is not discoverable. A pinch over the graph changes the selected point's Q multiplicatively (spreading widens
the band, which lowers Q), and the Q slider below is the reliable way. Hit radius is 48 dp, Material's floor, converted
per axis so the target is round in dp and not in fractions of a canvas that is not square.

**What the phone does differently, and why.** The point panel's rows are stacked instead of the desktop's one-row
−/value/+ steppers: a stepper is three 32 dp targets pressed repeatedly, and at 360 dp a label plus the desktop's 200 dp
slider plus its 72 dp value column does not fit with any gap at all. Sliders with the number printed above them get the
full width (328 dp at 360 dp, 379 dp at 411 dp), so the fine control is *better* than the desktop's. The five filter kinds
are `Canvas` paths drawn as the shape of each response (`EqFilterGlyph.kt`), and the six output kinds likewise
(`EqOutputKindIcon.kt`). `eq_graph_height`, `eq_handle_size`, `eq_handle_size_selected`, `eq_handle_font_size*` and the two
field widths stopped being desktop-only tokens with this phase and are now in Android's `DesktopSizes`, with
`eq_point_colors` in `DesktopEqPointColors.kt` — all under `DesktopTokenParityTest`, so point 3 is the same colour on both
machines.

**Writes are coalesced.** The desktop sends the whole equalizer on every drag step and that is fine there; on a phone each
step is also an FFI hop and a settings write, so `EqualizerViewModel` moves its state immediately and pushes the record
through a conflated channel whose single consumer writes at most one per frame. Conflated, not buffered: a drag's
intermediate curves are stale and only the newest is worth writing. Every mutator funnels through one `edit` that reads
the edit target's settings and writes them back, which is the same shape as the desktop's `edit_eq_target`.

**Which output is playing** is Kotlin's answer, not the engine's: `playback/ActiveOutputs.kt` registers an
`AudioManager.registerAudioDeviceCallback` *in the media service* (the car case is a phone in a pocket with the screen
off, so a screen-owned callback would be gone), prefers the playing `AudioTrack`'s own routed device when there is one,
and otherwise picks by rank — automotive bus > Bluetooth/USB > wired > speaker. It then calls `set_active_output`, and the
core switches profile with no sink reopen. Decision D13 has the full order, the key shapes and the `BLUETOOTH_CONNECT`
story (without it, API 31+ reports `Build.MODEL` as the product name, so nameless Bluetooth outputs share one profile; the
permission is offered from this screen only, never at app start).

**`Core::eq_points`** is the one Rust addition phase 18 needed, and the reason is worth keeping: a graph draws one handle
per point, and `EqualizerSettings.custom_points` is the curve kept *behind* a named preset — not the curve on screen while
that preset is chosen. The desktop page reads `EqualizerSettings::points()` directly; phase 16 flattened the record for
UniFFI without carrying that resolution across, which left the Android graph unable to show a preset's handles or start a
drag from one.

## Out of scope

- Anything about the Android screen that only a phone can show: the drag feel, whether the car's and the headphones'
  profiles really follow the route, whether the service keeps following with the screen off, and whether the Bluetooth
  name is available. The owner checklist in `apps/android/README.md` lists each one.
- Importing AutoEQ or Wavelet correction files. A reasonable follow-up: both are lists of peak/shelf points at a frequency,
  gain and Q, which is exactly `ParametricEq`'s own shape — an importer would mostly be a text parser.
