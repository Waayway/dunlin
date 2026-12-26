use app_catalog::{TrackListId, TrackListKind, TrackSort};
use app_core::{AlbumId, ArtistId, BlockedArtist, BlockedTrack, Playlist, PlaylistId, Track};

/// What a context menu was opened on. The variants carry the tracks the caller already
/// has loaded (an album/playlist page knows them, a sidebar row does not), so "Play
/// next" and "Add to playlist" can act without a second round trip — and are left out
/// of the menu when there is nothing to act on.
#[derive(Debug, Clone, PartialEq)]
pub enum MenuTarget {
    Track(Track),
    /// A track row on its own playlist's page: the same menu `Track` gets, plus
    /// "Remove from playlist" at the end. `position` is this entry's place in the
    /// playlist as the catalog fetched it (`Track::meta::playlist_position`), never the
    /// row's index on screen — see that field's doc for why the two can differ (D-1).
    PlaylistTrack {
        playlist: PlaylistId,
        position: usize,
        track: Track,
    },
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
    /// Not a thing to act on but a list to reorder: the sort menu above a track list
    /// (`sort_action.rs`). It reuses this menu so there is one popup, one anchoring rule
    /// and one backdrop in the app rather than a second, nearly identical one.
    TrackSort {
        list: TrackListId,
        kind: TrackListKind,
        current: TrackSort,
    },
}

/// What picking a menu row does.
#[derive(Debug, Clone, PartialEq)]
pub enum MenuAction {
    PlayNext,
    AddToQueue,
    /// Opens the playlist submenu in place, rather than acting straight away.
    ShowPlaylists,
    /// Carries the name along with the id so the confirmation toast can say which
    /// playlist (D-28).
    AddToPlaylist(PlaylistId, String),
    NewPlaylist,
    GoToAlbum(AlbumId),
    GoToArtist(ArtistId),
    ToggleFavorite,
    CopyShareLink,
    /// Carries the name along with the id so the confirm dialog can say which
    /// playlist, not its id (D-3).
    DeletePlaylist(PlaylistId, String),
    /// Removes one entry from a playlist by its fetch position (see
    /// `MenuTarget::PlaylistTrack`), never by the row's index on screen.
    RemoveFromPlaylist {
        playlist: PlaylistId,
        position: usize,
    },
    /// Never show or play this artist again. Carries the name as well as the id, because
    /// that is what the settings page's "Unblock" row has to show.
    BlockArtist(BlockedArtist),
    /// Never show or play this one track again.
    BlockTrack(BlockedTrack),
    /// Sorts the list the menu was opened for, and remembers the choice for it.
    SetSort(TrackSort),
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
    if let MenuTarget::TrackSort { kind, current, .. } = target {
        return sort_items(*kind, *current);
    }
    let mut items = Vec::new();
    if !tracks_of(target).is_empty() {
        items.push(item("Play next", MenuAction::PlayNext));
        items.push(item("Add to queue", MenuAction::AddToQueue));
        items.push(item("Add to playlist…", MenuAction::ShowPlaylists));
    }
    match target {
        MenuTarget::Track(track) | MenuTarget::PlaylistTrack { track, .. } => {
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
        // Returned above: a sort menu's rows are `sort_items`', not these.
        MenuTarget::Playlist { .. } | MenuTarget::TrackSort { .. } => {}
    }
    items.push(item(
        if is_favorite {
            "Remove from My Collection"
        } else {
            "Add to My Collection"
        },
        MenuAction::ToggleFavorite,
    ));
    items.push(item("Copy share link", MenuAction::CopyShareLink));
    // The block rows come last, under the favorite and share rows: they are the
    // destructive-feeling end of the menu, and they are only offered where the target
    // carries the name the settings page will need to offer an "Unblock" row.
    match target {
        MenuTarget::Track(track) | MenuTarget::PlaylistTrack { track, .. } => {
            items.push(item(
                "Block this track",
                MenuAction::BlockTrack(BlockedTrack {
                    id: track.id.clone(),
                    title: track.title.clone(),
                    artist_name: track.artist_name.clone(),
                }),
            ));
            items.push(item(
                &format!("Block {}", track.artist_name),
                MenuAction::BlockArtist(BlockedArtist {
                    id: track.artist_id.clone(),
                    name: track.artist_name.clone(),
                }),
            ));
        }
        MenuTarget::Album {
            artist: Some((id, name)),
            ..
        } => {
            items.push(item(
                &format!("Block {name}"),
                MenuAction::BlockArtist(BlockedArtist {
                    id: id.clone(),
                    name: name.clone(),
                }),
            ));
        }
        // A sort menu is returned above and has nothing to block; the rest carries no
        // name to show in an "Unblock" row.
        MenuTarget::Album { artist: None, .. }
        | MenuTarget::Artist { .. }
        | MenuTarget::Playlist { .. }
        | MenuTarget::TrackSort { .. } => {}
    }
    // Last of all: the one row only a playlist's own track-row menu offers, after the
    // block rows for the same reason they sit last — a destructive-feeling action.
    if let MenuTarget::PlaylistTrack {
        playlist, position, ..
    } = target
    {
        items.push(item(
            "Remove from playlist",
            MenuAction::RemoveFromPlaylist {
                playlist: playlist.clone(),
                position: *position,
            },
        ));
    }
    if let MenuTarget::Playlist { playlist, .. } = target {
        items.push(item(
            "Delete playlist…",
            MenuAction::DeletePlaylist(playlist.id.clone(), playlist.name.clone()),
        ));
    }
    items
}

/// The sort menu's rows: the list's own order first, then one row per field the list
/// offers. The active row carries the direction (an arrow for a field, a tick for the
/// list's own order) and picking it again flips it — [`TrackSort::toggled`] is what
/// decides that, so the rule is the same here and anywhere else a sort is picked.
fn sort_items(kind: TrackListKind, current: TrackSort) -> Vec<MenuItem> {
    let mut items = Vec::with_capacity(kind.fields().len() + 1);
    items.push(MenuItem {
        label: if current.is_none() {
            format!("{} ✓", kind.own_order_label())
        } else {
            kind.own_order_label().to_string()
        },
        action: MenuAction::SetSort(TrackSort::NONE),
    });
    for field in kind.fields() {
        let label = kind.field_label(*field);
        items.push(MenuItem {
            label: if current.field == Some(*field) {
                format!("{label} {}", current.direction.arrow())
            } else {
                label.to_string()
            },
            action: MenuAction::SetSort(current.toggled(*field)),
        });
    }
    items
}

/// The tracks a queue/playlist action on `target` would act on.
pub fn tracks_of(target: &MenuTarget) -> Vec<Track> {
    match target {
        MenuTarget::Track(track) | MenuTarget::PlaylistTrack { track, .. } => vec![track.clone()],
        MenuTarget::Album { tracks, .. } | MenuTarget::Playlist { tracks, .. } => tracks.clone(),
        MenuTarget::Artist { .. } | MenuTarget::TrackSort { .. } => Vec::new(),
    }
}

/// The public tidal.com link for `target` — plain text for the clipboard, the same
/// `/browse/<kind>/<id>` shape the web player uses. `None` for a sort menu: an ordering
/// is not a thing with a URL, and that menu has no share row to reach this.
pub fn share_link(target: &MenuTarget) -> Option<String> {
    let (kind, id) = match target {
        MenuTarget::Track(track) | MenuTarget::PlaylistTrack { track, .. } => {
            ("track", track.id.as_str().to_string())
        }
        MenuTarget::Album { id, .. } => ("album", id.as_str().to_string()),
        MenuTarget::Artist { id } => ("artist", id.as_str().to_string()),
        MenuTarget::Playlist { playlist, .. } => ("playlist", playlist.id.as_str().to_string()),
        MenuTarget::TrackSort { .. } => return None,
    };
    Some(format!("https://tidal.com/browse/{kind}/{id}"))
}

/// A short name for the menu's heading, so it is obvious what it will act on.
pub fn title(target: &MenuTarget) -> String {
    match target {
        MenuTarget::Track(track) | MenuTarget::PlaylistTrack { track, .. } => track.title.clone(),
        MenuTarget::Album { id, tracks, .. } => tracks
            .first()
            .map(|track| track.album_title.clone())
            .unwrap_or_else(|| id.as_str().to_string()),
        MenuTarget::Artist { id } => id.as_str().to_string(),
        MenuTarget::Playlist { playlist, .. } => playlist.name.clone(),
        MenuTarget::TrackSort { .. } => "Sort by".to_string(),
    }
}

/// Whether the menu's heading should show the AI badge: directly for a track, via its
/// first track for an album (`MenuTarget::Album` carries no `Album` of its own — see
/// `title`, above, doing the same for the album's name); never for an artist or
/// playlist, neither of which TIDAL labels AI-generated itself.
pub fn is_ai(target: &MenuTarget) -> bool {
    match target {
        MenuTarget::Track(track) | MenuTarget::PlaylistTrack { track, .. } => track.ai,
        MenuTarget::Album { tracks, .. } => tracks.first().is_some_and(|track| track.ai),
        MenuTarget::Artist { .. } | MenuTarget::Playlist { .. } | MenuTarget::TrackSort { .. } => {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use app_catalog::{SortDirection, SortField};
    use app_core::{Quality, TrackDuration, TrackId};

    use super::*;

    fn track() -> Track {
        Track {
            meta: Default::default(),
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
                MenuAction::BlockTrack(BlockedTrack {
                    id: TrackId::new("track-1"),
                    title: "Static Bloom".to_string(),
                    artist_name: "Nova Fenwick".to_string(),
                }),
                MenuAction::BlockArtist(BlockedArtist {
                    id: ArtistId::new("artist-1"),
                    name: "Nova Fenwick".to_string(),
                }),
            ]
        );
    }

    #[test]
    fn the_block_rows_name_the_artist_and_are_offered_for_an_album_too() {
        let labels: Vec<String> = items(&MenuTarget::Track(track()), false)
            .into_iter()
            .map(|item| item.label)
            .collect();
        assert!(labels.contains(&"Block this track".to_string()));
        assert!(
            labels.contains(&"Block Nova Fenwick".to_string()),
            "the row has to say who it blocks: {labels:?}"
        );

        let album = MenuTarget::Album {
            id: AlbumId::new("album-1"),
            artist: Some((ArtistId::new("artist-1"), "Nova Fenwick".to_string())),
            tracks: vec![track()],
        };
        assert!(
            actions(&album, false).contains(&MenuAction::BlockArtist(BlockedArtist {
                id: ArtistId::new("artist-1"),
                name: "Nova Fenwick".to_string(),
            }))
        );
        assert!(
            !actions(&album, false)
                .iter()
                .any(|action| matches!(action, MenuAction::BlockTrack(_))),
            "an album menu blocks the artist, not one of its tracks"
        );
    }

    #[test]
    fn an_album_with_no_artist_name_offers_no_block_row() {
        let album = MenuTarget::Album {
            id: AlbumId::new("album-1"),
            artist: None,
            tracks: vec![track()],
        };
        assert!(
            !actions(&album, false)
                .iter()
                .any(|action| matches!(action, MenuAction::BlockArtist(_))),
            "a block entry with no name to show would be unreachable in settings"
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
        assert!(labels(false).contains(&"Add to My Collection".to_string()));
        assert!(labels(true).contains(&"Remove from My Collection".to_string()));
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
        assert!(actions(&target, true).contains(&MenuAction::DeletePlaylist(
            PlaylistId::new("playlist-1"),
            "Deep Focus".to_string()
        )));
        assert!(
            !actions(&MenuTarget::Track(track()), false)
                .iter()
                .any(|a| matches!(a, MenuAction::DeletePlaylist(..)))
        );
    }

    /// D-1: the row menu is where "Remove from playlist" now lives (the bare "✕" is
    /// gone), carrying the entry's fetch position — a plain track menu gets no such row
    /// at all, since it was not opened on a playlist's own page.
    #[test]
    fn only_a_playlist_track_menu_offers_remove_from_playlist() {
        let target = MenuTarget::PlaylistTrack {
            playlist: PlaylistId::new("playlist-1"),
            position: 7,
            track: track(),
        };
        assert!(
            actions(&target, false).contains(&MenuAction::RemoveFromPlaylist {
                playlist: PlaylistId::new("playlist-1"),
                position: 7,
            })
        );
        assert!(
            !actions(&MenuTarget::Track(track()), false)
                .iter()
                .any(|a| matches!(a, MenuAction::RemoveFromPlaylist { .. })),
            "a track menu opened away from a playlist page has nothing to remove"
        );
    }

    /// The rest of a playlist track's menu (queue, playlist, navigation, favorite,
    /// share, block) matches a plain track menu row for row — only the trailing
    /// "Remove from playlist" differs.
    #[test]
    fn a_playlist_track_menu_otherwise_matches_a_plain_track_menu() {
        let plain = actions(&MenuTarget::Track(track()), false);
        let in_playlist = actions(
            &MenuTarget::PlaylistTrack {
                playlist: PlaylistId::new("playlist-1"),
                position: 0,
                track: track(),
            },
            false,
        );
        assert_eq!(in_playlist.len(), plain.len() + 1);
        assert_eq!(in_playlist[..plain.len()], plain);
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
            share_link(&MenuTarget::Track(track())).as_deref(),
            Some("https://tidal.com/browse/track/track-1")
        );
        assert_eq!(
            share_link(&MenuTarget::Album {
                id: AlbumId::new("album-1"),
                artist: None,
                tracks: Vec::new(),
            })
            .as_deref(),
            Some("https://tidal.com/browse/album/album-1")
        );
        assert_eq!(
            share_link(&MenuTarget::Artist {
                id: ArtistId::new("artist-1")
            })
            .as_deref(),
            Some("https://tidal.com/browse/artist/artist-1")
        );
        assert_eq!(
            share_link(&MenuTarget::Playlist {
                playlist: playlist(),
                tracks: Vec::new(),
            })
            .as_deref(),
            Some("https://tidal.com/browse/playlist/playlist-1")
        );
    }

    fn sort_target(kind: TrackListKind, current: TrackSort) -> MenuTarget {
        MenuTarget::TrackSort {
            list: kind.list_id("abc"),
            kind,
            current,
        }
    }

    #[test]
    fn a_sort_menu_offers_the_lists_own_order_and_every_field_it_has_data_for() {
        let target = sort_target(TrackListKind::Album, TrackSort::NONE);
        let labels: Vec<String> = items(&target, false)
            .into_iter()
            .map(|item| item.label)
            .collect();
        assert_eq!(
            labels,
            vec![
                "Album order ✓".to_string(),
                "Title".to_string(),
                "Artist".to_string(),
                "Duration".to_string(),
                "Popularity".to_string(),
            ]
        );
    }

    #[test]
    fn a_sort_menu_has_none_of_the_queue_favorite_or_share_rows() {
        let actions = actions(
            &sort_target(TrackListKind::Favorites, TrackSort::NONE),
            true,
        );
        assert!(!actions.contains(&MenuAction::PlayNext));
        assert!(!actions.contains(&MenuAction::AddToQueue));
        assert!(!actions.contains(&MenuAction::ToggleFavorite));
        assert!(!actions.contains(&MenuAction::CopyShareLink));
        assert!(
            actions
                .iter()
                .all(|action| matches!(action, MenuAction::SetSort(_)))
        );
        assert_eq!(
            share_link(&sort_target(TrackListKind::Favorites, TrackSort::NONE)),
            None
        );
    }

    #[test]
    fn the_active_field_shows_its_direction_and_picking_it_again_flips_it() {
        let current = TrackSort::by(SortField::Title);
        let rows = items(&sort_target(TrackListKind::Playlist, current), false);
        let title_row = rows
            .iter()
            .find(|row| row.label.starts_with("Title"))
            .expect("no Title row");
        assert_eq!(title_row.label, "Title ↑");
        assert_eq!(
            title_row.action,
            MenuAction::SetSort(TrackSort {
                field: Some(SortField::Title),
                direction: SortDirection::Descending,
            })
        );
        let other = rows
            .iter()
            .find(|row| row.label == "Duration")
            .expect("no Duration row");
        assert_eq!(
            other.action,
            MenuAction::SetSort(TrackSort::by(SortField::Duration)),
            "picking another field starts from that field's own direction"
        );
        assert_eq!(
            rows[0].label, "Playlist order",
            "the tick moves to whatever is active"
        );
    }

    #[test]
    fn the_history_sort_menu_names_its_date_after_what_it_is() {
        let labels: Vec<String> =
            items(&sort_target(TrackListKind::History, TrackSort::NONE), false)
                .into_iter()
                .map(|item| item.label)
                .collect();
        assert!(labels.contains(&"Date played".to_string()));
        assert!(!labels.contains(&"Date added".to_string()));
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
