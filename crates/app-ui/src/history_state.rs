use app_core::{TopArtist, TopTrack};

/// Rows per page of "recently played".
pub const PAGE_SIZE: u32 = 50;

/// How far back "most played" looks, in seconds (30 days).
pub const MOST_PLAYED_WINDOW_SECS: u64 = 30 * 24 * 60 * 60;

/// How many entries each "most played" list shows.
pub const TOP_LIMIT: u32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HistoryTab {
    #[default]
    Recent,
    MostPlayed,
}

/// Both "most played" lists, loaded together so the tab has one `Loadable` rather than
/// two that can disagree about whether they are ready.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HistoryTop {
    pub tracks: Vec<TopTrack>,
    pub artists: Vec<TopArtist>,
}

impl HistoryTop {
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty() && self.artists.is_empty()
    }
}

/// The start of the "most played" window, given now. Saturating, so a clock before the
/// epoch-plus-30-days cannot wrap into a window that excludes everything.
pub fn most_played_since(now_unix: u64) -> u64 {
    now_unix.saturating_sub(MOST_PLAYED_WINDOW_SECS)
}

/// "just now" / "14 minutes ago" / "3 hours ago" / "yesterday" / "6 days ago" /
/// "3 weeks ago". Coarse on purpose: the exact second a track was played is noise, and
/// this avoids a date-formatting dependency for a string nobody reads precisely.
///
/// A `played_at` in the future (a clock that moved backwards) reads as "just now" rather
/// than as a negative age.
pub fn relative_time(now_unix: u64, played_at: u64) -> String {
    let seconds = now_unix.saturating_sub(played_at);
    let minutes = seconds / 60;
    let hours = minutes / 60;
    let days = hours / 24;
    match (minutes, hours, days) {
        (0, _, _) => "just now".to_string(),
        (1, _, _) => "1 minute ago".to_string(),
        (minutes, 0, _) => format!("{minutes} minutes ago"),
        (_, 1, _) => "1 hour ago".to_string(),
        (_, hours, 0) => format!("{hours} hours ago"),
        (_, _, 1) => "yesterday".to_string(),
        (_, _, days) if days < 14 => format!("{days} days ago"),
        (_, _, days) => format!("{} weeks ago", days / 7),
    }
}

/// How much of the track was actually played, as `m:ss`-free prose: a history row is
/// about "did I really listen to this", not about a timecode.
pub fn listened_label(listened_secs: u64) -> String {
    match listened_secs {
        0 => "nothing".to_string(),
        seconds if seconds < 60 => format!("{seconds}s"),
        seconds if seconds < 3_600 => format!("{}m {}s", seconds / 60, seconds % 60),
        seconds => format!("{}h {}m", seconds / 3_600, (seconds % 3_600) / 60),
    }
}

pub fn plays_label(plays: u32) -> String {
    if plays == 1 {
        "1 play".to_string()
    } else {
        format!("{plays} plays")
    }
}

/// The "Recently played" empty state (D18): filtering to nothing must not claim the
/// user has never listened to anything — it says so only when `filter_text` is empty.
pub fn empty_history_message(filter_text: &str) -> String {
    if filter_text.is_empty() {
        "Nothing here yet. Tracks show up once you have listened to them.".to_string()
    } else {
        format!("No plays match \"{filter_text}\".")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000;
    const MINUTE: u64 = 60;
    const HOUR: u64 = 60 * MINUTE;
    const DAY: u64 = 24 * HOUR;

    #[test]
    fn an_empty_filter_says_never_listened() {
        assert_eq!(
            empty_history_message(""),
            "Nothing here yet. Tracks show up once you have listened to them."
        );
    }

    #[test]
    fn a_non_matching_filter_names_itself_instead_of_claiming_no_history() {
        assert_eq!(
            empty_history_message("harbor"),
            "No plays match \"harbor\"."
        );
    }

    #[test]
    fn relative_time_covers_every_band() {
        for (ago, expected) in [
            (0, "just now"),
            (59, "just now"),
            (MINUTE, "1 minute ago"),
            (14 * MINUTE, "14 minutes ago"),
            (59 * MINUTE, "59 minutes ago"),
            (HOUR, "1 hour ago"),
            (3 * HOUR, "3 hours ago"),
            (23 * HOUR, "23 hours ago"),
            (DAY, "yesterday"),
            (6 * DAY, "6 days ago"),
            (13 * DAY, "13 days ago"),
            (21 * DAY, "3 weeks ago"),
        ] {
            assert_eq!(relative_time(NOW, NOW - ago), expected, "{ago}s ago");
        }
    }

    #[test]
    fn a_timestamp_in_the_future_reads_as_just_now() {
        assert_eq!(relative_time(NOW, NOW + 10 * DAY), "just now");
    }

    #[test]
    fn listened_labels_scale_with_the_time() {
        assert_eq!(listened_label(0), "nothing");
        assert_eq!(listened_label(45), "45s");
        assert_eq!(listened_label(60), "1m 0s");
        assert_eq!(listened_label(195), "3m 15s");
        assert_eq!(listened_label(3_600), "1h 0m");
        assert_eq!(listened_label(5_400), "1h 30m");
    }

    #[test]
    fn plays_label_is_singular_for_one() {
        assert_eq!(plays_label(0), "0 plays");
        assert_eq!(plays_label(1), "1 play");
        assert_eq!(plays_label(12), "12 plays");
    }

    #[test]
    fn the_most_played_window_is_thirty_days_and_never_wraps() {
        assert_eq!(most_played_since(NOW), NOW - 30 * DAY);
        assert_eq!(most_played_since(0), 0);
    }

    #[test]
    fn an_empty_top_is_empty_only_when_both_lists_are() {
        assert!(HistoryTop::default().is_empty());
        let one_artist = HistoryTop {
            tracks: Vec::new(),
            artists: vec![TopArtist {
                artist: app_core::ArtistId::new("ar1"),
                name: "Someone".to_string(),
                plays: 2,
            }],
        };
        assert!(!one_artist.is_empty());
    }
}
