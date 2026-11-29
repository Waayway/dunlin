use app_core::{AlbumId, ArtistId, Playlist, PlaylistId, Track};

/// What a context menu was opened on. The variants carry the tracks the caller already
/// has loaded (an album/playlist page knows them, a sidebar row does not), so "Play
/// next" and "Add to playlist" can act without a second round trip — and are left out
/// of the menu when there is nothing to act on.
#[derive(Debug, Clone, PartialEq)]
pub enum MenuTarget {
    Track(Track),
    Album {
        id: AlbumId,
        artist: Option<(ArtistId, String)>,
        tracks: Vec<Track>,
    },
    Artist {
        id: ArtistId,
    },
    Playlist {
        playlist: Playlist,
        tracks: Vec<Track>,
    },
}

/// What picking a menu row does.
#[derive(Debug, Clone, PartialEq)]
pub enum MenuAction {
    PlayNext,
    AddToQueue,
    /// Opens the playlist submenu in place, rather than acting straight away.
    ShowPlaylists,
    AddToPlaylist(PlaylistId),
    NewPlaylist,
    GoToAlbum(AlbumId),
    GoToArtist(ArtistId),
    ToggleFavorite,
    CopyShareLink,
    DeletePlaylist(PlaylistId),
}

#[derive(Debug, Clone, PartialEq)]
pub struct MenuItem {
    pub label: String,
    pub action: MenuAction,
}

fn item(label: &str, action: MenuAction) -> MenuItem {
    MenuItem {
        label: label.to_string(),
        action,
    }
}

/// The rows to show for `target`. `is_favorite` is what the favorites cache says about
/// this exact id (see `components/favorites.rs`), so one menu row covers both adding
/// and removing.
pub fn items(target: &MenuTarget, is_favorite: bool) -> Vec<MenuItem> {
    let mut items = Vec::new();
    if !tracks_of(target).is_empty() {
        items.push(item("Play next", MenuAction::PlayNext));
        items.push(item("Add to queue", MenuAction::AddToQueue));
        items.push(item("Add to playlist…", MenuAction::ShowPlaylists));
    }
    match target {
        MenuTarget::Track(track) => {
            items.push(item(
                "Go to album",
                MenuAction::GoToAlbum(track.album_id.clone()),
            ));
            items.push(item(
                "Go to artist",
                MenuAction::GoToArtist(track.artist_id.clone()),
            ));
        }
        MenuTarget::Album { artist, .. } => {
            if let Some((id, _)) = artist {
                items.push(item("Go to artist", MenuAction::GoToArtist(id.clone())));
            }
        }
        MenuTarget::Artist { id } => {
            items.push(item("Go to artist", MenuAction::GoToArtist(id.clone())));
        }
        MenuTarget::Playlist { .. } => {}
    }
    items.push(item(
        if is_favorite {
            "Remove favorite"
        } else {
            "Add favorite"
        },
        MenuAction::ToggleFavorite,
    ));
    items.push(item("Copy share link", MenuAction::CopyShareLink));
    if let MenuTarget::Playlist { playlist, .. } = target {
        items.push(item(
            "Delete playlist…",
            MenuAction::DeletePlaylist(playlist.id.clone()),
        ));
    }
    items
}

/// The tracks a queue/playlist action on `target` would act on.
pub fn tracks_of(target: &MenuTarget) -> Vec<Track> {
    match target {
        MenuTarget::Track(track) => vec![track.clone()],
        MenuTarget::Album { tracks, .. } | MenuTarget::Playlist { tracks, .. } => tracks.clone(),
        MenuTarget::Artist { .. } => Vec::new(),
    }
}

/// The public tidal.com link for `target` — plain text for the clipboard, the same
/// `/browse/<kind>/<id>` shape the web player uses.
pub fn share_link(target: &MenuTarget) -> String {
    let (kind, id) = match target {
        MenuTarget::Track(track) => ("track", track.id.as_str().to_string()),
        MenuTarget::Album { id, .. } => ("album", id.as_str().to_string()),
        MenuTarget::Artist { id } => ("artist", id.as_str().to_string()),
        MenuTarget::Playlist { playlist, .. } => ("playlist", playlist.id.as_str().to_string()),
    };
    format!("https://tidal.com/browse/{kind}/{id}")
}

/// A short name for the menu's heading, so it is obvious what it will act on.
pub fn title(target: &MenuTarget) -> String {
    match target {
        MenuTarget::Track(track) => track.title.clone(),
        MenuTarget::Album { id, tracks, .. } => tracks
            .first()
            .map(|track| track.album_title.clone())
            .unwrap_or_else(|| id.as_str().to_string()),
        MenuTarget::Artist { id } => id.as_str().to_string(),
        MenuTarget::Playlist { playlist, .. } => playlist.name.clone(),
    }
}

/// Whether the menu's heading should show the AI badge: directly for a track, via its
/// first track for an album (`MenuTarget::Album` carries no `Album` of its own — see
/// `title`, above, doing the same for the album's name); never for an artist or
/// playlist, neither of which TIDAL labels AI-generated itself.
pub fn is_ai(target: &MenuTarget) -> bool {
    match target {
        MenuTarget::Track(track) => track.ai,
        MenuTarget::Album { tracks, .. } => tracks.first().is_some_and(|track| track.ai),
        MenuTarget::Artist { .. } | MenuTarget::Playlist { .. } => false,
    }
}

#[cfg(test)]
mod tests {
    use app_core::{Quality, TrackDuration, TrackId};

    use super::*;

    fn track() -> Track {
        Track {
            id: TrackId::new("track-1"),
            title: "Static Bloom".to_string(),
            artist_id: ArtistId::new("artist-1"),
            artist_name: "Nova Fenwick".to_string(),
            album_id: AlbumId::new("album-1"),
            album_title: "Amber Static".to_string(),
            track_number: 1,
            disc_number: 1,
            duration: TrackDuration::from_secs(200),
            quality: Quality::Lossless,
            explicit: false,
            ai: false,
            cover: None,
        }
    }

    fn playlist() -> Playlist {
        Playlist {
            id: PlaylistId::new("playlist-1"),
            name: "Deep Focus".to_string(),
            track_ids: Vec::new(),
            cover: None,
            creator: Some("Fake User".to_string()),
            track_count: 3,
            description: None,
        }
    }

    fn actions(target: &MenuTarget, is_favorite: bool) -> Vec<MenuAction> {
        items(target, is_favorite)
            .into_iter()
            .map(|item| item.action)
            .collect()
    }

    #[test]
    fn a_track_menu_offers_the_queue_playlist_navigation_and_favorite_rows() {
        assert_eq!(
            actions(&MenuTarget::Track(track()), false),
            vec![
                MenuAction::PlayNext,
                MenuAction::AddToQueue,
                MenuAction::ShowPlaylists,
                MenuAction::GoToAlbum(AlbumId::new("album-1")),
                MenuAction::GoToArtist(ArtistId::new("artist-1")),
                MenuAction::ToggleFavorite,
                MenuAction::CopyShareLink,
            ]
        );
    }

    #[test]
    fn the_favorite_row_says_what_it_will_do() {
        let target = MenuTarget::Track(track());
        let labels = |favorite| {
            items(&target, favorite)
                .into_iter()
                .map(|item| item.label)
                .collect::<Vec<_>>()
        };
        assert!(labels(false).contains(&"Add favorite".to_string()));
        assert!(labels(true).contains(&"Remove favorite".to_string()));
    }

    #[test]
    fn an_album_menu_has_no_go_to_album_row_and_only_links_a_known_artist() {
        let with_artist = MenuTarget::Album {
            id: AlbumId::new("album-1"),
            artist: Some((ArtistId::new("artist-1"), "Nova Fenwick".to_string())),
            tracks: vec![track()],
        };
        let linked = actions(&with_artist, false);
        assert!(linked.contains(&MenuAction::GoToArtist(ArtistId::new("artist-1"))));
        assert!(!linked.iter().any(|a| matches!(a, MenuAction::GoToAlbum(_))));

        let without_artist = MenuTarget::Album {
            id: AlbumId::new("album-1"),
            artist: None,
            tracks: vec![track()],
        };
        assert!(
            !actions(&without_artist, false)
                .iter()
                .any(|a| matches!(a, MenuAction::GoToArtist(_)))
        );
    }

    #[test]
    fn a_playlist_menu_can_be_deleted_and_a_track_menu_cannot() {
        let target = MenuTarget::Playlist {
            playlist: playlist(),
            tracks: vec![track()],
        };
        assert!(
            actions(&target, true)
                .contains(&MenuAction::DeletePlaylist(PlaylistId::new("playlist-1")))
        );
        assert!(
            !actions(&MenuTarget::Track(track()), false)
                .iter()
                .any(|a| matches!(a, MenuAction::DeletePlaylist(_)))
        );
    }

    #[test]
    fn a_target_with_no_known_tracks_hides_the_queue_and_playlist_rows() {
        let empty = MenuTarget::Playlist {
            playlist: playlist(),
            tracks: Vec::new(),
        };
        let actions = actions(&empty, false);
        assert!(!actions.contains(&MenuAction::PlayNext));
        assert!(!actions.contains(&MenuAction::AddToQueue));
        assert!(!actions.contains(&MenuAction::ShowPlaylists));
        assert!(actions.contains(&MenuAction::CopyShareLink));
    }

    #[test]
    fn share_links_use_the_browse_url_for_every_kind() {
        assert_eq!(
            share_link(&MenuTarget::Track(track())),
            "https://tidal.com/browse/track/track-1"
        );
        assert_eq!(
            share_link(&MenuTarget::Album {
                id: AlbumId::new("album-1"),
                artist: None,
                tracks: Vec::new(),
            }),
            "https://tidal.com/browse/album/album-1"
        );
        assert_eq!(
            share_link(&MenuTarget::Artist {
                id: ArtistId::new("artist-1")
            }),
            "https://tidal.com/browse/artist/artist-1"
        );
        assert_eq!(
            share_link(&MenuTarget::Playlist {
                playlist: playlist(),
                tracks: Vec::new(),
            }),
            "https://tidal.com/browse/playlist/playlist-1"
        );
    }

    #[test]
    fn the_menu_title_names_what_it_acts_on() {
        assert_eq!(title(&MenuTarget::Track(track())), "Static Bloom");
        assert_eq!(
            title(&MenuTarget::Album {
                id: AlbumId::new("album-1"),
                artist: None,
                tracks: vec![track()],
            }),
            "Amber Static"
        );
        assert_eq!(
            title(&MenuTarget::Playlist {
                playlist: playlist(),
                tracks: Vec::new(),
            }),
            "Deep Focus"
        );
    }

    #[test]
    fn the_heading_badge_follows_the_track_or_the_albums_first_track() {
        let mut ai_track = track();
        ai_track.ai = true;

        assert!(is_ai(&MenuTarget::Track(ai_track.clone())));
        assert!(!is_ai(&MenuTarget::Track(track())));

        assert!(is_ai(&MenuTarget::Album {
            id: AlbumId::new("album-1"),
            artist: None,
            tracks: vec![ai_track],
        }));
        assert!(!is_ai(&MenuTarget::Album {
            id: AlbumId::new("album-1"),
            artist: None,
            tracks: vec![track()],
        }));
        assert!(!is_ai(&MenuTarget::Album {
            id: AlbumId::new("album-1"),
            artist: None,
            tracks: Vec::new(),
        }));

        assert!(!is_ai(&MenuTarget::Artist {
            id: ArtistId::new("artist-1")
        }));
        assert!(!is_ai(&MenuTarget::Playlist {
            playlist: playlist(),
            tracks: Vec::new(),
        }));
    }

    #[test]
    fn tracks_of_collects_what_a_queue_action_would_use() {
        assert_eq!(tracks_of(&MenuTarget::Track(track())).len(), 1);
        assert_eq!(
            tracks_of(&MenuTarget::Album {
                id: AlbumId::new("album-1"),
                artist: None,
                tracks: vec![track(), track()],
            })
            .len(),
            2
        );
        assert!(
            tracks_of(&MenuTarget::Artist {
                id: ArtistId::new("artist-1")
            })
            .is_empty()
        );
    }
}
