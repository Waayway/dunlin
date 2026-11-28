//! Turning TIDAL's hi-res DASH manifests into something playable.
//!
//! Two halves: [`mpd`] reads the bits of the manifest XML `tidlers` does not
//! expose (the segment timeline above all), and [`stream`] combines those with
//! `tidlers`' own parsed `DashManifest` into an `app_core::DashStream`.

mod mpd;
mod stream;

pub(crate) use stream::to_dash_stream;
