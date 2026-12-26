/// "1 track" / "6 tracks" (D-35) — every plain count-plus-noun label in the shell goes
/// through this, so none of them regress to the singular form "1 tracks" used to print.
pub(crate) fn plural(count: usize, singular: &str) -> String {
    if count == 1 {
        format!("1 {singular}")
    } else {
        format!("{count} {singular}s")
    }
}

/// An album/playlist header's own meta line (D-43): total playing time, rounded to the
/// nearest minute ("24 min") — not pluralized like [`plural`], since "min" is already an
/// abbreviation and "24 mins" is not the style anywhere else in the shell.
pub(crate) fn total_minutes_label(tracks: &[app_core::Track]) -> String {
    let total_secs: u64 = tracks.iter().map(|track| track.duration.as_secs()).sum();
    format!("{} min", (total_secs + 30) / 60)
}

#[cfg(test)]
mod total_minutes_tests {
    use app_core::{AlbumId, ArtistId, Quality, Track, TrackDuration, TrackId};

    use super::*;

    fn track(secs: u64) -> Track {
        Track {
            meta: Default::default(),
            id: TrackId::new("t"),
            title: "T".to_string(),
            artist_id: ArtistId::new("a"),
            artist_name: "A".to_string(),
            album_id: AlbumId::new("al"),
            album_title: "Al".to_string(),
            track_number: 1,
            disc_number: 1,
            duration: TrackDuration::from_secs(secs),
            quality: Quality::Lossless,
            explicit: false,
            ai: false,
            cover: None,
        }
    }

    #[test]
    fn sums_and_rounds_to_the_nearest_minute() {
        assert_eq!(total_minutes_label(&[track(60), track(60)]), "2 min");
        assert_eq!(total_minutes_label(&[track(89)]), "1 min");
        assert_eq!(total_minutes_label(&[track(91)]), "2 min");
    }

    #[test]
    fn an_empty_list_is_zero_minutes() {
        assert_eq!(total_minutes_label(&[]), "0 min");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_stays_singular() {
        assert_eq!(plural(1, "track"), "1 track");
    }

    #[test]
    fn everything_else_gets_an_s() {
        assert_eq!(plural(0, "track"), "0 tracks");
        assert_eq!(plural(2, "track"), "2 tracks");
        assert_eq!(plural(103, "track"), "103 tracks");
    }
}
