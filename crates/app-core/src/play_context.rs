use crate::{AlbumId, ArtistId, PlaylistId};

/// What a queue was started from, for the "container listens show in Recently Played,
/// track-only ones do not" play-reporting rule (see `docs/research/prior-art.md`) and for
/// `PlaybackSession.source_type`/`source_id`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum PlayContext {
    Album(AlbumId),
    Playlist(PlaylistId),
    Artist(ArtistId),
    Mix(String),
    Search,
    Favorites,
    #[default]
    None,
}

impl PlayContext {
    /// The TIDAL wire name for this context's container type (`ALBUM`/`PLAYLIST`/`MIX`/
    /// `ARTIST`), or `None` for anything that is not a container — `Search`/`Favorites`
    /// are not a TIDAL container kind and `None` means "no context at all" (per the
    /// prior-art rule, a track-only listen with no source is not shown in Recently
    /// Played, only counted in play statistics).
    pub fn source_type(&self) -> Option<&'static str> {
        match self {
            PlayContext::Album(_) => Some("ALBUM"),
            PlayContext::Playlist(_) => Some("PLAYLIST"),
            PlayContext::Artist(_) => Some("ARTIST"),
            PlayContext::Mix(_) => Some("MIX"),
            PlayContext::Search | PlayContext::Favorites | PlayContext::None => None,
        }
    }

    /// The id TIDAL expects alongside `source_type` — `None` whenever `source_type` is.
    pub fn source_id(&self) -> Option<&str> {
        match self {
            PlayContext::Album(id) => Some(id.as_str()),
            PlayContext::Playlist(id) => Some(id.as_str()),
            PlayContext::Artist(id) => Some(id.as_str()),
            PlayContext::Mix(id) => Some(id.as_str()),
            PlayContext::Search | PlayContext::Favorites | PlayContext::None => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_none() {
        assert_eq!(PlayContext::default(), PlayContext::None);
    }

    #[test]
    fn containers_report_their_tidal_source_type_and_id() {
        assert_eq!(
            PlayContext::Album(AlbumId::new("al1")).source_type(),
            Some("ALBUM")
        );
        assert_eq!(
            PlayContext::Album(AlbumId::new("al1")).source_id(),
            Some("al1")
        );
        assert_eq!(
            PlayContext::Playlist(PlaylistId::new("pl1")).source_type(),
            Some("PLAYLIST")
        );
        assert_eq!(
            PlayContext::Artist(ArtistId::new("ar1")).source_type(),
            Some("ARTIST")
        );
        assert_eq!(
            PlayContext::Mix("mix1".to_string()).source_type(),
            Some("MIX")
        );
        assert_eq!(
            PlayContext::Mix("mix1".to_string()).source_id(),
            Some("mix1")
        );
    }

    #[test]
    fn non_containers_have_no_source_type_or_id() {
        for context in [
            PlayContext::Search,
            PlayContext::Favorites,
            PlayContext::None,
        ] {
            assert_eq!(context.source_type(), None);
            assert_eq!(context.source_id(), None);
        }
    }
}
