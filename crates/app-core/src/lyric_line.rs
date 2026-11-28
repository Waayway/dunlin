use std::time::Duration;

/// One line of a track's lyrics.
///
/// `time` is the line's start offset into the track. It is `Some` on every line of a
/// synced lyric and `None` on every line of a plain one — see [`crate::Lyrics`] for why
/// that invariant matters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricLine {
    pub time: Option<Duration>,
    pub text: String,
}

impl LyricLine {
    pub fn synced(time: Duration, text: impl Into<String>) -> Self {
        Self {
            time: Some(time),
            text: text.into(),
        }
    }

    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            time: None,
            text: text.into(),
        }
    }
}
