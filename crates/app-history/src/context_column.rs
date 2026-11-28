use app_core::{AlbumId, ArtistId, PlayContext, PlaylistId};

/// `PlayContext` as the two nullable columns the `plays` table stores it in.
///
/// Reuses `PlayContext::source_type`/`source_id` for the container kinds (so the stored
/// name is the same `ALBUM`/`PLAYLIST`/`ARTIST`/`MIX` TIDAL itself uses) and adds the two
/// kinds those deliberately report as "not a container", since the local history does
/// want to remember that a queue came from a search or from favorites.
pub fn to_columns(context: &PlayContext) -> (Option<String>, Option<String>) {
    match context {
        PlayContext::Search => (Some("SEARCH".to_string()), None),
        PlayContext::Favorites => (Some("FAVORITES".to_string()), None),
        PlayContext::None => (None, None),
        container => (
            container.source_type().map(str::to_string),
            container.source_id().map(str::to_string),
        ),
    }
}

/// The inverse. An unknown or inconsistent pair (a type this version does not know, or a
/// container type with no id) reads back as `PlayContext::None` rather than failing the
/// whole query: a row written by a newer version should cost its context, not the page.
pub fn from_columns(context_type: Option<String>, context_id: Option<String>) -> PlayContext {
    match (context_type.as_deref(), context_id) {
        (Some("ALBUM"), Some(id)) => PlayContext::Album(AlbumId::new(id)),
        (Some("PLAYLIST"), Some(id)) => PlayContext::Playlist(PlaylistId::new(id)),
        (Some("ARTIST"), Some(id)) => PlayContext::Artist(ArtistId::new(id)),
        (Some("MIX"), Some(id)) => PlayContext::Mix(id),
        (Some("SEARCH"), _) => PlayContext::Search,
        (Some("FAVORITES"), _) => PlayContext::Favorites,
        _ => PlayContext::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_context_kind_round_trips() {
        for context in [
            PlayContext::Album(AlbumId::new("al1")),
            PlayContext::Playlist(PlaylistId::new("pl1")),
            PlayContext::Artist(ArtistId::new("ar1")),
            PlayContext::Mix(String::from("mix1")),
            PlayContext::Search,
            PlayContext::Favorites,
            PlayContext::None,
        ] {
            let (kind, id) = to_columns(&context);
            assert_eq!(from_columns(kind, id), context);
        }
    }

    #[test]
    fn containers_are_stored_under_tidals_own_names() {
        assert_eq!(
            to_columns(&PlayContext::Album(AlbumId::new("al1"))),
            (Some("ALBUM".to_string()), Some("al1".to_string()))
        );
    }

    #[test]
    fn an_unknown_or_half_written_context_reads_back_as_none() {
        assert_eq!(
            from_columns(Some("PODCAST".to_string()), Some("p1".to_string())),
            PlayContext::None
        );
        assert_eq!(
            from_columns(Some("ALBUM".to_string()), None),
            PlayContext::None
        );
        assert_eq!(
            from_columns(None, Some("al1".to_string())),
            PlayContext::None
        );
    }
}
