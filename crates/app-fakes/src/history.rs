use std::sync::Arc;

use app_core::{Play, PlayContext, PlayHistory, PlaylistId, Track};
use app_history::SqliteHistory;

use crate::data::build_tracks;

/// Seconds in a day, for laying the sample plays out over the last few weeks.
const DAY: u64 = 24 * 60 * 60;

/// A play history for `--fake` mode: the **real** SQLite store, in memory, pre-filled
/// with a few weeks of plays.
///
/// In memory, so `--fake` touches no disk and no real history — and the real store rather
/// than a second in-memory implementation, so fake mode exercises the actual queries
/// (paging, the text filter, the most-played grouping) instead of a look-alike.
///
/// `now_unix` is passed in rather than read from the clock so the caller (and a
/// screenshot) decides what "the last 30 days" means.
pub fn fake_history(now_unix: u64) -> Arc<dyn PlayHistory> {
    match SqliteHistory::in_memory() {
        Ok(store) => {
            for play in sample_plays(now_unix) {
                let _ = store.record_now(&play);
            }
            Arc::new(store)
        }
        // Unreachable in practice (an in-memory open has nothing to fail on), and
        // `--fake` mode has nowhere to surface it, so the page just shows an empty
        // history rather than taking the app down.
        Err(err) => {
            eprintln!("fake history unavailable: {err}");
            Arc::new(app_history::NoopPlayHistory)
        }
    }
}

/// Sample plays: a handful of tracks, some played several times, spread over the last
/// five weeks so the "last 30 days" window has something both inside and outside it.
fn sample_plays(now_unix: u64) -> Vec<Play> {
    let tracks = build_tracks();
    let find = |id: &str| tracks.iter().find(|track| track.id.as_str() == id).cloned();

    // (track id, how long ago in days, how many times, what it was played from)
    let plan: [(&str, u64, u32, PlayContext); 7] = [
        (
            "track-low-tide-radio-01",
            0,
            6,
            PlayContext::Album(app_core::AlbumId::new("album-low-tide-radio")),
        ),
        ("track-amber-static-01", 1, 4, PlayContext::Favorites),
        (
            "track-low-tide-radio-03",
            2,
            3,
            PlayContext::Playlist(PlaylistId::new("playlist-deep-focus")),
        ),
        ("track-paper-weather-02", 4, 2, PlayContext::Search),
        (
            "track-amber-static-03",
            9,
            2,
            PlayContext::Artist(app_core::ArtistId::new("artist-nova-fenwick")),
        ),
        ("track-paper-weather-05", 20, 1, PlayContext::None),
        // Older than the 30-day "most played" window, so it only shows under Recently
        // played — which is exactly the case worth being able to screenshot.
        (
            "track-sundown-freight-01",
            35,
            5,
            PlayContext::Album(app_core::AlbumId::new("album-sundown-freight")),
        ),
    ];

    let mut plays = Vec::new();
    for (id, days_ago, times, context) in plan {
        let Some(track) = find(id) else {
            continue;
        };
        for repeat in 0..times {
            plays.push(play_of(
                &track,
                now_unix.saturating_sub(days_ago * DAY + u64::from(repeat) * 2_000),
                context.clone(),
            ));
        }
    }
    plays
}

fn play_of(track: &Track, played_at: u64, context: PlayContext) -> Play {
    Play {
        track: track.id.clone(),
        title: track.title.clone(),
        artist_id: track.artist_id.clone(),
        artist_name: track.artist_name.clone(),
        album_id: track.album_id.clone(),
        album_title: track.album_title.clone(),
        cover: track.cover.clone(),
        duration: track.duration,
        quality: track.quality,
        played_at,
        // Most of the track, which is what a counted listen looks like.
        listened_secs: track.duration.as_secs().saturating_sub(5),
        context,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::{RecentPlays, TopPeriod};

    const NOW: u64 = 1_800_000_000;

    fn recent(history: &Arc<dyn PlayHistory>, filter: &str) -> Vec<app_core::RecordedPlay> {
        pollster::block_on(history.recent(RecentPlays {
            filter: filter.to_string(),
            limit: 100,
            offset: 0,
        }))
        .expect("the query runs")
    }

    #[test]
    fn the_fake_history_has_plays_to_show() {
        let history = fake_history(NOW);
        let rows = recent(&history, "");
        assert_eq!(rows.len(), 23);
        // Newest first: the six plays of Low Tide lead.
        assert_eq!(rows[0].play.title, "Low Tide");
    }

    #[test]
    fn the_filter_works_against_the_fake_data() {
        let history = fake_history(NOW);
        let rows = recent(&history, "harbor");
        assert!(rows.is_empty(), "no sample play is called that");
        let rows = recent(&history, "static");
        assert!(rows.iter().all(|row| {
            row.play.title.to_lowercase().contains("static")
                || row.play.album_title.to_lowercase().contains("static")
        }));
        assert!(!rows.is_empty());
    }

    #[test]
    fn the_last_thirty_days_leave_the_oldest_track_out_of_most_played() {
        let history = fake_history(NOW);
        let since = NOW - 30 * DAY;
        let top = pollster::block_on(history.top_tracks(TopPeriod::since(since), 10))
            .expect("the query runs");
        assert_eq!(top[0].plays, 6);
        assert_eq!(top[0].title, "Low Tide");
        assert!(
            !top.iter()
                .any(|entry| entry.track.as_str() == "track-sundown-freight-01"),
            "the 35-day-old play is outside the window"
        );

        let artists = pollster::block_on(history.top_artists(TopPeriod::since(since), 10))
            .expect("the query runs");
        assert!(artists[0].plays >= top[0].plays, "artists aggregate tracks");
    }
}
