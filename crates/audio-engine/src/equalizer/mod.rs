//! The parametric equalizer: up to twelve biquad sections on the output (peaking,
//! shelving or a low/high-pass slope — see [`BandKind`]), with automatic headroom.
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
//! 3. **the equalizer**: automatic headroom, then the bands;
//! 4. **the volume slider**'s ramp ([`crate::engine`]), last, because it is the one stage
//!    the listener is holding — it must not change what the equalizer does, and the
//!    equalizer must not change what the slider reads.
//!
//! A flat curve is skipped entirely (not "applied with 0 dB gains"), so with the
//! equalizer at Flat the samples that reach the sink are bit for bit the ones that
//! reached it before this module existed.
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
//! # Headroom
//!
//! Boosting a band would otherwise push the signal over full scale, so the stage turns
//! the whole signal down first, by the curve's own worst case plus a margin — see
//! [`EqCurve::headroom_db`] and [`HEADROOM_MARGIN_DB`]. The worst case is *measured* from
//! the combined magnitude response rather than taken from the largest band gain: two
//! neighbouring bands turned up overlap, and the sum between them is what would clip. A
//! curve that only cuts is left at 0 dB headroom — there is nothing to protect against,
//! and turning the track down as well would be rude.
//!
//! The guarantee that follows is about steady state: a sine at any frequency, at full
//! scale, comes out below full scale with the margin to spare (which is what the engine's
//! full-scale test checks). A filter's step response can overshoot its settled value, so
//! the margin is kept back for the start of a note rather than spent on level.

mod band;
mod curve;
mod stage;

pub use band::{BandKind, EqBand};
pub use curve::{EqCurve, HEADROOM_MARGIN_DB};
pub use stage::Equalizer;

#[cfg(test)]
mod tests;
