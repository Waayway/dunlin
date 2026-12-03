//! Two synthetic libraries the distribution tests and the metric report measure
//! against, chosen to bracket the owner's complaint: a realistic-shaped catalogue and
//! a deliberately extreme one.

use app_core::Track;

use super::fixtures::track;

/// 120 artists, Zipf-sized (`round(205 / rank)`, so 205, 102, 68, 51, 41, ... tracks),
/// each artist's tracks spread across albums of ten — the shape behind the measured
/// numbers in decision D14 and this phase's report.
pub(super) fn zipf_library() -> Vec<Track> {
    let mut tracks = Vec::new();
    for rank in 1..=120u32 {
        let size = ((205.0 / rank as f64).round() as u32).max(1);
        let artist = format!("artist-{rank}");
        for i in 0..size {
            let album = format!("{artist}-album-{}", i / 10);
            tracks.push(track(&artist, &album, i % 10 + 1));
        }
    }
    tracks
}

/// Two artists with 400 tracks each (40 albums of ten) plus 60 artists with five tracks
/// each: 73% of the library from two artists, the case decision D14 calls out as one
/// where some alternation is unavoidable regardless of the algorithm.
pub(super) fn two_heavy_library() -> Vec<Track> {
    let mut tracks = Vec::new();
    for big in 0..2 {
        let artist = format!("big-{big}");
        for i in 0..400u32 {
            let album = format!("{artist}-album-{}", i / 10);
            tracks.push(track(&artist, &album, i % 10 + 1));
        }
    }
    for small in 0..60 {
        let artist = format!("small-{small}");
        for i in 0..5u32 {
            tracks.push(track(&artist, &format!("{artist}-album"), i + 1));
        }
    }
    tracks
}
