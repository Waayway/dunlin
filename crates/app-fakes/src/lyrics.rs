use std::time::Duration;

use app_core::{BoxFuture, CoreError, LyricLine, Lyrics, LyricsProvider, TrackId};

use crate::sim::Sim;

/// A short synced lyric for two of the fixture tracks, a plain one for a third, and no
/// lyrics for everything else — enough to screenshot every state of the lyrics panel
/// (synced with a highlighted line, plain, and the empty "no lyrics" state) without a
/// TIDAL account.
///
/// Honours the same [`Sim`] (delay / forced failure) the fake catalog and library use, so
/// the panel's `Loading` and `Failed` states are reachable from the same two hidden flags.
pub struct FakeLyrics {
    sim: Sim,
}

impl FakeLyrics {
    pub fn new() -> Self {
        Self::with_sim(Sim::default())
    }

    pub fn with_sim(sim: Sim) -> Self {
        Self { sim }
    }
}

impl Default for FakeLyrics {
    fn default() -> Self {
        Self::new()
    }
}

/// `(seconds, centiseconds, text)` — written the way an LRC stamp reads, so the fixture
/// stays easy to eyeball against a screenshot.
type Stamped = (u64, u32, &'static str);

const LOW_TIDE: &[Stamped] = &[
    (0, 80, "Low tide, the harbour holds its breath"),
    (6, 20, "salt on the window, radio hum"),
    (12, 40, "I count the buoys out past the wall"),
    (18, 90, "one for every year you were gone"),
    (25, 30, ""),
    (28, 10, "Low tide, and the gulls go quiet"),
    (34, 50, "the pier lights flicker, then they hold"),
    (41, 0, "I'll wait here until the water turns"),
    (47, 60, "I'll wait here until it's cold"),
    (55, 20, "Low tide"),
    (61, 0, "low tide"),
    (68, 40, "the harbour holds its breath"),
];

const STATIC_BLOOM: &[Stamped] = &[
    (1, 50, "Amber static on the wire"),
    (7, 0, "a bloom of light where the signal dies"),
    (13, 25, "you said the quiet was a kind of choir"),
    (19, 75, "I never learned the words"),
    (26, 10, "Static bloom, static bloom"),
    (32, 40, "nothing on the dial but you"),
];

const PLAIN_SALT_YEARS: &str = concat!(
    "Salt years, counted on a rope\n",
    "knot for every winter here\n",
    "\n",
    "No one writes the harbour down\n",
    "so I keep it in my ear\n",
);

fn synced(provider: &str, stamps: &[Stamped]) -> Lyrics {
    Lyrics {
        lines: stamps
            .iter()
            .map(|&(secs, centis, text)| {
                LyricLine::synced(
                    Duration::from_millis(secs * 1_000 + u64::from(centis) * 10),
                    text,
                )
            })
            .collect(),
        synced: true,
        provider: Some(provider.to_string()),
    }
}

fn plain(provider: &str, text: &str) -> Lyrics {
    Lyrics {
        lines: text.lines().map(LyricLine::plain).collect(),
        synced: false,
        provider: Some(provider.to_string()),
    }
}

fn lyrics_for(id: &TrackId) -> Option<Lyrics> {
    match id.as_str() {
        "track-low-tide-radio-01" => Some(synced("Fake Lyrics Co.", LOW_TIDE)),
        "track-amber-static-01" => Some(synced("Fake Lyrics Co.", STATIC_BLOOM)),
        "track-low-tide-radio-03" => Some(plain("Fake Lyrics Co.", PLAIN_SALT_YEARS)),
        _ => None,
    }
}

impl LyricsProvider for FakeLyrics {
    fn lyrics(&self, id: TrackId) -> BoxFuture<'_, Result<Option<Lyrics>, CoreError>> {
        Box::pin(async move {
            self.sim.check().await?;
            Ok(lyrics_for(&id))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fetch(id: &str) -> Option<Lyrics> {
        pollster::block_on(FakeLyrics::new().lyrics(TrackId::new(id)))
            .expect("the fake never fails without a Sim")
    }

    #[test]
    fn the_first_track_of_low_tide_radio_has_a_synced_lyric() {
        let lyrics = fetch("track-low-tide-radio-01").expect("a synced lyric");
        assert!(lyrics.synced);
        assert_eq!(lyrics.lines.len(), LOW_TIDE.len());
        assert_eq!(lyrics.provider.as_deref(), Some("Fake Lyrics Co."));
    }

    #[test]
    fn the_fake_synced_lyrics_uphold_the_sorted_and_stamped_invariant() {
        for id in ["track-low-tide-radio-01", "track-amber-static-01"] {
            let lyrics = fetch(id).expect("a synced lyric");
            assert!(lyrics.lines.iter().all(|line| line.time.is_some()), "{id}");
            assert!(
                lyrics
                    .lines
                    .windows(2)
                    .all(|pair| pair[0].time <= pair[1].time),
                "{id} is not sorted"
            );
        }
    }

    #[test]
    fn a_highlighted_line_can_be_found_partway_through() {
        let lyrics = fetch("track-low-tide-radio-01").expect("a synced lyric");
        assert_eq!(lyrics.current_line(Duration::from_secs(0)), None);
        assert_eq!(lyrics.current_line(Duration::from_millis(6_200)), Some(1));
        assert_eq!(lyrics.current_line(Duration::from_secs(70)), Some(11));
    }

    #[test]
    fn one_fixture_track_has_plain_lyrics_and_most_have_none() {
        let plain = fetch("track-low-tide-radio-03").expect("a plain lyric");
        assert!(!plain.synced);
        assert!(plain.lines.iter().all(|line| line.time.is_none()));
        assert_eq!(fetch("track-paper-weather-02"), None);
    }

    #[test]
    fn a_failing_sim_fails_the_lookup() {
        let provider = FakeLyrics::with_sim(Sim {
            delay: None,
            fail: true,
        });
        assert!(
            pollster::block_on(provider.lyrics(TrackId::new("track-low-tide-radio-01"))).is_err()
        );
    }
}
