/// One line of lyrics; `at_ms` is `None` on every line of an unsynced lyric.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricsLine {
    pub at_ms: Option<u64>,
    pub text: String,
}

/// A track's lyrics. An empty `lines` means the track has none — a normal answer, not a
/// failure, which is why there is no separate "no lyrics" error.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Lyrics {
    pub track_id: String,
    pub lines: Vec<LyricsLine>,
    pub synced: bool,
    /// Who supplied them, for the attribution line TIDAL's provider requires.
    pub provider: Option<String>,
}

impl Lyrics {
    pub(crate) fn from_core(track_id: String, lyrics: Option<app_core::Lyrics>) -> Self {
        let Some(lyrics) = lyrics else {
            return Self {
                track_id,
                ..Self::default()
            };
        };
        Self {
            track_id,
            lines: lyrics
                .lines
                .into_iter()
                .map(|line| LyricsLine {
                    at_ms: line.time.map(|time| time.as_millis() as u64),
                    text: line.text,
                })
                .collect(),
            synced: lyrics.synced,
            provider: lyrics.provider,
        }
    }
}
