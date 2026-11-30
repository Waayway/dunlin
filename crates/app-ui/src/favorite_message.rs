/// Which kind of favorite a toggle is about. Also the key a pending toggle is filed
/// under (`favorite_pending.rs`), so one track and one album that happen to share an id
/// string never answer for each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum FavoriteKind {
    Track,
    Album,
    Artist,
    Playlist,
}

/// The longest error text a toast carries. `tidal-api` already cuts TIDAL's response body
/// to 120 characters (`status_message.rs`); this is the backstop for everything else that
/// can become a `CoreError` string, so one runaway message cannot take over the window.
const REASON_CHARS: usize = 160;

/// The longest title a toast quotes, so "Couldn't like …" stays readable next to a track
/// whose name is a paragraph.
const TITLE_CHARS: usize = 60;

/// "Couldn't like \"Static Bloom\": HTTP 403 Forbidden: …" — what the user sees when a
/// favorite add/remove was refused. The verb follows the kind, because liking a track and
/// following an artist are not the same word.
pub(crate) fn favorite_failure_toast(
    kind: FavoriteKind,
    adding: bool,
    title: &str,
    reason: &str,
) -> String {
    let (verb, tail) = match (kind, adding) {
        (FavoriteKind::Track, true) => ("like", ""),
        (FavoriteKind::Track, false) => ("unlike", ""),
        (FavoriteKind::Artist, true) => ("follow", ""),
        (FavoriteKind::Artist, false) => ("unfollow", ""),
        (FavoriteKind::Album, true) => ("add", " to your albums"),
        (FavoriteKind::Album, false) => ("remove", " from your albums"),
        (FavoriteKind::Playlist, true) => ("add", " to your playlists"),
        (FavoriteKind::Playlist, false) => ("remove", " from your playlists"),
    };
    let reason = short_reason(reason);
    match named(title) {
        Some(title) => format!("Couldn't {verb} \"{title}\"{tail}: {reason}"),
        None => format!("Couldn't {verb} {}{tail}: {reason}", kind.anonymous()),
    }
}

/// What the user sees when the favorite id set itself could not be loaded, so no heart on
/// any page can be trusted.
pub(crate) fn favorite_load_failure_toast(reason: &str) -> String {
    format!("Couldn't load your favorites: {}", short_reason(reason))
}

impl FavoriteKind {
    /// Stands in for a title the caller does not have (an empty player bar, a menu on a
    /// row whose name never loaded).
    fn anonymous(self) -> &'static str {
        match self {
            FavoriteKind::Track => "this track",
            FavoriteKind::Album => "this album",
            FavoriteKind::Artist => "this artist",
            FavoriteKind::Playlist => "this playlist",
        }
    }
}

/// A title worth quoting: trimmed, one line, and cut to `TITLE_CHARS`.
fn named(title: &str) -> Option<String> {
    let title = collapse(title);
    (!title.is_empty()).then(|| truncate(&title, TITLE_CHARS))
}

/// One line, no runaway length. The full, untruncated error goes to `tracing::warn!`.
pub(crate) fn short_reason(reason: &str) -> String {
    let reason = collapse(reason);
    if reason.is_empty() {
        return "no reason given".to_string();
    }
    truncate(&reason, REASON_CHARS)
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Cuts on a character boundary — titles and TIDAL's `userMessage` are not ASCII.
fn truncate(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let kept: String = text.chars().take(max_chars).collect();
    format!("{kept}…")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_like_names_the_track_and_the_reason() {
        assert_eq!(
            favorite_failure_toast(
                FavoriteKind::Track,
                true,
                "Static Bloom",
                "HTTP 403 Forbidden: {\"userMessage\":\"nope\"}"
            ),
            "Couldn't like \"Static Bloom\": HTTP 403 Forbidden: {\"userMessage\":\"nope\"}"
        );
    }

    #[test]
    fn removing_a_like_says_unlike() {
        assert_eq!(
            favorite_failure_toast(FavoriteKind::Track, false, "Static Bloom", "HTTP 500"),
            "Couldn't unlike \"Static Bloom\": HTTP 500"
        );
    }

    #[test]
    fn an_artist_is_followed_not_liked() {
        assert_eq!(
            favorite_failure_toast(FavoriteKind::Artist, true, "Nocturne Engines", "HTTP 500"),
            "Couldn't follow \"Nocturne Engines\": HTTP 500"
        );
        assert_eq!(
            favorite_failure_toast(FavoriteKind::Artist, false, "Nocturne Engines", "HTTP 500"),
            "Couldn't unfollow \"Nocturne Engines\": HTTP 500"
        );
    }

    #[test]
    fn an_album_and_a_playlist_name_the_list_they_belong_to() {
        assert_eq!(
            favorite_failure_toast(FavoriteKind::Album, true, "Amber Static", "HTTP 500"),
            "Couldn't add \"Amber Static\" to your albums: HTTP 500"
        );
        assert_eq!(
            favorite_failure_toast(FavoriteKind::Playlist, false, "Commute", "HTTP 500"),
            "Couldn't remove \"Commute\" from your playlists: HTTP 500"
        );
    }

    #[test]
    fn a_missing_title_falls_back_to_the_kind() {
        assert_eq!(
            favorite_failure_toast(FavoriteKind::Track, true, "   ", "HTTP 500"),
            "Couldn't like this track: HTTP 500"
        );
    }

    #[test]
    fn a_very_long_title_is_cut() {
        let message = favorite_failure_toast(FavoriteKind::Track, true, &"a".repeat(200), "HTTP 1");
        assert_eq!(
            message,
            format!("Couldn't like \"{}…\": HTTP 1", "a".repeat(60))
        );
    }

    #[test]
    fn a_very_long_reason_is_cut_to_one_line() {
        let reason = format!("HTTP 500\n{}", "b".repeat(400));
        let message = favorite_failure_toast(FavoriteKind::Track, true, "Song", &reason);
        assert!(message.starts_with("Couldn't like \"Song\": HTTP 500 bbb"));
        assert!(message.ends_with('…'));
        assert!(!message.contains('\n'));
    }

    #[test]
    fn an_empty_reason_still_says_something() {
        assert_eq!(
            favorite_failure_toast(FavoriteKind::Track, true, "Song", ""),
            "Couldn't like \"Song\": no reason given"
        );
    }

    #[test]
    fn a_failed_id_load_says_so_in_one_line() {
        assert_eq!(
            favorite_load_failure_toast("network error: down"),
            "Couldn't load your favorites: network error: down"
        );
    }
}
