/// What the user asked to play. The facade turns this into a queue, so no shell ever
/// builds one itself — which is what lets the same call work against the fakes and
/// against TIDAL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaySource {
    SingleTrack {
        id: String,
    },
    Album {
        id: String,
        start_at: Option<String>,
    },
    Playlist {
        id: String,
        start_at: Option<String>,
    },
    ArtistTopTracks {
        id: String,
        start_at: Option<String>,
    },
    /// An explicit list, used by search results and the history page.
    Tracks {
        ids: Vec<String>,
        label: String,
        start_at: Option<String>,
    },
}

impl PlaySource {
    /// The track the user actually pressed, if they pressed one. A refusal names it
    /// (`"AI tracks are off: turn on to play X"`), and it is also where the queue starts.
    pub(crate) fn start_at(&self) -> Option<&str> {
        match self {
            Self::SingleTrack { id } => Some(id),
            Self::Album { start_at, .. }
            | Self::Playlist { start_at, .. }
            | Self::ArtistTopTracks { start_at, .. }
            | Self::Tracks { start_at, .. } => start_at.as_deref(),
        }
    }

    /// How the source reads in an error message.
    pub(crate) fn describe(&self) -> String {
        match self {
            Self::SingleTrack { id } => format!("track {id}"),
            Self::Album { id, .. } => format!("album {id}"),
            Self::Playlist { id, .. } => format!("playlist {id}"),
            Self::ArtistTopTracks { id, .. } => format!("artist {id}"),
            Self::Tracks { label, .. } if !label.is_empty() => label.clone(),
            Self::Tracks { .. } => "that list".to_string(),
        }
    }
}
