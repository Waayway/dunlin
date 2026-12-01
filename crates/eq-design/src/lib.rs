//! The RBJ "Audio EQ Cookbook" biquad formulas, in one place, so `audio-engine` (which
//! turns them into live filters) and `app-core` (which turns them into the dB response
//! curve the settings graph draws) design exactly the same filter from exactly the same
//! numbers. One formula, not two copies that could drift apart.
//!
//! Five band kinds, all second order: a peaking "bell", a low shelf, a high shelf, a
//! low-pass and a high-pass. Frequency, gain and Q mean the same thing on every kind
//! that uses them, with two exceptions documented where they matter: a low-pass or
//! high-pass ignores gain entirely ([`BandKind::uses_gain`]), and both shelves read `q`
//! as the cookbook's shelf slope `S` rather than the peaking filter's bandwidth ratio
//! (see [`design`]).
//!
//! No dependency on `audio-engine` or `app-core` on purpose: this crate only knows
//! plain numbers in, coefficients or a magnitude out, which is what lets both of them
//! depend on it without depending on each other.

mod band_kind;
mod band_spec;
mod design;
mod magnitude;

pub use band_kind::BandKind;
pub use band_spec::BandSpec;
pub use design::design;
pub use magnitude::magnitude_db;

#[cfg(test)]
mod tests;
