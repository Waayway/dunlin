use app_core::Lyrics;
use tidlers::client::models::track::LyricsResponse;

use super::parse::to_lyrics;

/// Maps tidlers' lyrics response to ours: the synced `subtitles` blob when it carries
/// timed lines, the plain `lyrics` text otherwise, `None` when neither does.
///
/// `right_to_left` is carried by the response but deliberately not mapped: the theme has
/// no RTL text direction token yet, so there is nothing in the view that could honour it,
/// and a field nothing reads is worse than no field.
pub fn map_lyrics(response: &LyricsResponse) -> Option<Lyrics> {
    to_lyrics(
        response.lyrics_provider.clone(),
        response.subtitles.as_deref(),
        response.lyrics.as_deref(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hand-written fixtures matching `tidlers::client::models::track::LyricsResponse`'s
    /// serde field names (camelCase, read from the vendored source — the same approach
    /// phase 1b's mapping tests use).
    const SYNCED: &str = r#"{
        "trackId": 231039906,
        "lyricsProvider": "lyricfind",
        "providerCommontrackId": "common-1",
        "providerLyricsId": "lyrics-1",
        "lyrics": "Static bloom\nin the amber light",
        "subtitles": "[00:12.40]Static bloom\r\n[00:18.90]in the amber light\r\n",
        "isRightToLeft": false
    }"#;

    const PLAIN_ONLY: &str = r#"{
        "trackId": 1,
        "lyricsProvider": "lyricfind",
        "providerCommontrackId": null,
        "providerLyricsId": null,
        "lyrics": "Just the words\n\nand a second verse",
        "subtitles": null,
        "isRightToLeft": false
    }"#;

    const NEITHER: &str = r#"{
        "trackId": 2,
        "lyricsProvider": null,
        "providerCommontrackId": null,
        "providerLyricsId": null,
        "lyrics": null,
        "subtitles": null,
        "isRightToLeft": false
    }"#;

    fn parse(json: &str) -> LyricsResponse {
        serde_json::from_str(json).expect("the fixture matches the response shape")
    }

    #[test]
    fn a_synced_response_maps_to_synced_lines_with_its_provider() {
        let lyrics = map_lyrics(&parse(SYNCED)).expect("synced lyrics");
        assert!(lyrics.synced);
        assert_eq!(lyrics.provider.as_deref(), Some("lyricfind"));
        assert_eq!(lyrics.lines.len(), 2);
        assert_eq!(lyrics.lines[0].text, "Static bloom");
        assert_eq!(
            lyrics.lines[0].time,
            Some(std::time::Duration::from_millis(12_400))
        );
        assert_eq!(
            lyrics.lines[1].time,
            Some(std::time::Duration::from_millis(18_900))
        );
    }

    #[test]
    fn a_response_with_only_plain_text_maps_to_unsynced_lines() {
        let lyrics = map_lyrics(&parse(PLAIN_ONLY)).expect("plain lyrics");
        assert!(!lyrics.synced);
        assert_eq!(lyrics.lines.len(), 3);
        assert!(lyrics.lines.iter().all(|line| line.time.is_none()));
        assert_eq!(lyrics.lines[1].text, "");
    }

    #[test]
    fn a_response_with_neither_field_maps_to_no_lyrics() {
        assert_eq!(map_lyrics(&parse(NEITHER)), None);
    }
}
