use serde::{Deserialize, Serialize};

/// Which tab the Now Playing view's right-hand panel last showed. Lives here rather
/// than in `app-ui` because it is persisted — the same split [`crate::ThemeChoice`]
/// already uses: this crate owns the choice, `app-ui` owns what each one renders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NowPlayingTab {
    #[default]
    Lyrics,
    Queue,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_lyrics() {
        assert_eq!(NowPlayingTab::default(), NowPlayingTab::Lyrics);
    }

    #[test]
    fn round_trips_through_json_in_snake_case() {
        assert_eq!(
            serde_json::to_string(&NowPlayingTab::Queue).unwrap(),
            "\"queue\""
        );
        assert_eq!(
            serde_json::from_str::<NowPlayingTab>("\"lyrics\"").unwrap(),
            NowPlayingTab::Lyrics
        );
    }
}
