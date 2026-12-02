//! The parametric equalizer: up to twelve biquad sections on the output (peaking,
//! shelving or a low/high-pass slope — see [`BandKind`]), an optional automatic headroom,
//! and a peak limiter that backstops whatever headroom (or none) leaves behind.
//!
//! It is a stage on *everything the engine plays* rather than a per-track multiplier: the
//! playback worker runs it on each buffer on its way to the sink, so it applies to TIDAL
//! streams today and to local files the day there are any, and it keeps its filter state
//! across a track boundary (including the overlap of a crossfade, where both tracks are
//! already mixed into one buffer by then). That is also why a change takes effect
//! mid-track, unlike ReplayGain and leveling, which are fixed when a track is loaded.
//!
//! # Gain staging
//!
//! The order the worker applies things in, which nothing here may reorder:
//!
//! 1. **decoded** samples (resampled to the output rate if the policy asks for it);
//! 2. **ReplayGain / loudness leveling** — one multiplier per track
//!    ([`crate::loudness::track_scale`]), so the equalizer is fed a signal that has
//!    already been evened out and a boosted band means the same thing on a quiet track
//!    and a loud one;
//! 3. **the equalizer**: automatic headroom (if it is on), then the bands, then the
//!    [`Limiter`];
//! 4. **the volume slider**'s ramp ([`crate::engine`]), last, because it is the one stage
//!    the listener is holding — it must not change what the equalizer does, and the
//!    equalizer must not change what the slider reads.
//!
//! A flat curve is skipped entirely (not "applied with 0 dB gains"), so with the
//! equalizer at Flat the samples that reach the sink are bit for bit the ones that
//! reached it before this module existed, and with no limiter and no delay — see
//! "Clipping protection" below for why the limiter is not part of that bypass.
//!
//! # Changing the curve while it plays
//!
//! Dragging a point sends a new curve many times a second. [`Equalizer::retune`] rebuilds
//! only the coefficients, matched to the existing chain by position, and leaves every
//! section's running state (its last two in/out samples) exactly where it was — the
//! opposite of building a fresh [`Equalizer`], which starts every section at silence.
//! Continuity is what a biquad is sensitive to: resetting it mid-note is an audible step,
//! while a coefficient that merely changes is a far smaller, usually inaudible transient.
//! The playback worker uses `retune` whenever a stage already exists for the current
//! format and only falls back to a fresh build when the format itself changes or no stage
//! exists yet (nothing has reached the sink since the curve went flat).
//!
//! # Headroom — automatic, and off by default
//!
//! Boosting a band pushes the signal towards (and, on a hot master, over) full scale.
//! Through phase 12 the stage protected against this unconditionally, by turning the
//! *whole* signal down first, by the curve's own worst case plus a margin — which is also
//! what made boosting a band quieter overall rather than louder: the brief this phase
//! fixes. That attenuation — [`EqCurve::headroom_db`]/[`HEADROOM_MARGIN_DB`] — still
//! exists, but only runs when the caller asks for it via [`Equalizer::new`]/
//! [`Equalizer::retune`]'s `auto_headroom` flag, which the settings page wires to
//! `EqualizerSettings::auto_headroom` (`app-core`) — off by default, and for any
//! settings file from before this flag existed. Off, a boosted band keeps its own full
//! gain and nothing else is turned down to make room for it, which is what an equalizer
//! is for; the [`Limiter`] below is what keeps that from clipping instead.
//!
//! The worst case, when the flag is on, is *measured* from the combined magnitude
//! response rather than taken from the largest band gain: two neighbouring bands turned
//! up overlap, and the sum between them is what would clip. A curve that only cuts is
//! left at 0 dB headroom either way — there is nothing to protect against, and turning
//! the track down as well would be rude.
//!
//! The guarantee that follows, with the flag on, is about steady state: a sine at any
//! frequency, at full scale, comes out below full scale with the margin to spare (which
//! is what the engine's full-scale test checks). A filter's step response can overshoot
//! its settled value, so the margin is kept back for the start of a note rather than
//! spent on level — and is also why headroom alone was never airtight, flag on or off.
//!
//! # Clipping protection: the limiter
//!
//! [`Limiter`] runs last in the equalizer stage, active whenever the stage is (a flat
//! curve and no pre-amp still skip it entirely, same bypass as everything else here —
//! see the playback worker's gain-staging comment). It is a lookahead peak limiter, not
//! another headroom multiplier: instead of turning the signal down by a fixed amount
//! decided ahead of time, it only reduces gain for the handful of milliseconds around a
//! sample that would actually exceed [`CEILING_DB`], and only by as much as that sample
//! needs. A track that never gets close to the ceiling reaches the sink unchanged (see
//! the limiter's own "bit-exact" doc section) — this is what makes the automatic
//! headroom above optional rather than load-bearing: with it off, the limiter is the
//! only thing standing between a boosted band and a clipped sample, and it is
//! transparent until the moment it is actually needed.
//!
//! The limiter's lookahead means its output lags its input by a small, constant number
//! of frames. Nothing compensates for this explicitly: the playback worker's
//! `frames_written` only ever counts frames that have *left* this stage, so a lookahead
//! buffer holding frames back does not inflate it the way it inflates, say, a sink's own
//! output latency ([`AudioSink::latency`](crate::sink::AudioSink::latency), which *is*
//! subtracted) — those frames simply are not counted yet. The one place this needs
//! deliberate handling is the two kinds of discontinuity nothing else here has: a seek or
//! a fresh `Load` discards whatever the limiter is still holding (it belongs to audio
//! that is no longer going to play, the same reason the resampler is rebuilt there) and
//! a real end of track — no `QueueNext`-ed next track — flushes it instead, so the last
//! couple of milliseconds are not silently dropped. A gapless or crossfade boundary does
//! neither: the limiter is a stage on the *output*, like the equalizer it follows, and
//! keeps running across it precisely because nothing else here stops for a track
//! boundary either.

mod band;
mod curve;
mod limiter;
mod stage;

pub use band::{BandKind, EqBand};
pub use curve::{EqCurve, HEADROOM_MARGIN_DB};
pub use limiter::{CEILING_DB, Limiter};
pub use stage::Equalizer;

#[cfg(test)]
mod tests;
