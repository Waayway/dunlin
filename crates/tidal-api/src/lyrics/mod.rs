//! Lyrics: the LRC-style parser (`timestamp`, `parse`), the response mapping
//! (`response`), the per-session cache (`cache`) and the `LyricsProvider` over TIDAL's
//! endpoint (`provider`).

mod cache;
mod parse;
mod provider;
mod response;
mod timestamp;

pub use provider::TidalLyrics;
