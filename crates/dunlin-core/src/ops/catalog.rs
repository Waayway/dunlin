use app_core::{AlbumId, ArtistId, PlaylistId, RecentPlays, TrackId};

use crate::Core;
use crate::dto::{
    Album, AlbumDetail, Artist, ArtistDetail, HistoryEntry, HomeFeed, HomeItem, LibraryPage,
    Lyrics, Playlist, PlaylistDetail, SearchResults, Shelf, Track,
};
use crate::error::FacadeError;

/// One page of history is as much as any screen shows at once; the rest is paged by a
/// later call once there is a UI that asks for it.
const HISTORY_PAGE: u32 = 200;

impl Core {
    /// The home feed. Shelves whose items are all filtered out are dropped rather than
    /// left as a title with nothing under it, and an AI-labelled album is dropped from a
    /// recommendation shelf while AI tracks are off (decision D4).
    pub async fn home(&self) -> Result<HomeFeed, FacadeError> {
        let sections = self.services.catalog.home().await?;
        let allow_ai = self.filter().allow_ai;
        let shelves = sections
            .into_iter()
            .enumerate()
            .filter_map(|(index, section)| {
                let is_recommendation = Shelf::is_recommendation_title(&section.title);
                let items: Vec<HomeItem> = section
                    .items
                    .into_iter()
                    .filter(|item| allow_ai || !is_recommendation || !is_ai(item))
                    .map(home_item)
                    .collect();
                (!items.is_empty()).then(|| Shelf {
                    id: format!("shelf-{index}"),
                    title: section.title,
                    items,
                    is_recommendation,
                })
            })
            .collect();
        Ok(HomeFeed { shelves })
    }

    /// Search. The one list that keeps AI-tagged tracks while they are off: decision D4
    /// is explicit that an exact-title search must still find them, badged, and that
    /// refusing them is [`Core::play`]'s job, not search's.
    pub async fn search(&self, query: String) -> Result<SearchResults, FacadeError> {
        let results = self.services.catalog.search(query.clone()).await?;
        Ok(SearchResults {
            query,
            tracks: self.remembered(results.tracks),
            albums: results.albums.into_iter().map(Album::from).collect(),
            artists: results.artists.into_iter().map(Artist::from).collect(),
        })
    }

    pub async fn album(&self, id: String) -> Result<AlbumDetail, FacadeError> {
        let detail = self.services.catalog.album(AlbumId::new(id)).await?;
        Ok(AlbumDetail {
            album: detail.album.into(),
            tracks: self.playable_dto(detail.tracks),
        })
    }

    pub async fn artist(&self, id: String) -> Result<ArtistDetail, FacadeError> {
        let detail = self.services.catalog.artist(ArtistId::new(id)).await?;
        Ok(ArtistDetail {
            artist: detail.artist.into(),
            top_tracks: self.playable_dto(detail.top_tracks),
            albums: detail.albums.into_iter().map(Album::from).collect(),
        })
    }

    pub async fn playlist(&self, id: String) -> Result<PlaylistDetail, FacadeError> {
        let detail = self.services.catalog.playlist(PlaylistId::new(id)).await?;
        Ok(PlaylistDetail {
            playlist: detail.playlist.into(),
            tracks: self.playable_dto(detail.tracks),
        })
    }

    /// The user's collection. Four calls, because that is what the trait offers and a
    /// collection screen shows all four at once.
    pub async fn library(&self) -> Result<LibraryPage, FacadeError> {
        let tracks = self.services.library.favorite_tracks().await?;
        let albums = self.services.library.favorite_albums().await?;
        let artists = self.services.library.favorite_artists().await?;
        let playlists = self.services.library.playlists().await?;
        Ok(LibraryPage {
            favorite_tracks: self.playable_dto(tracks),
            albums: albums.into_iter().map(Album::from).collect(),
            artists: artists.into_iter().map(Artist::from).collect(),
            playlists: playlists.into_iter().map(Playlist::from).collect(),
        })
    }

    /// The local play history, newest first. Filtered like any other playable list, so
    /// a track blocked since it was played is not offered again.
    pub async fn history(&self) -> Result<Vec<HistoryEntry>, FacadeError> {
        let plays = self
            .services
            .history
            .recent(RecentPlays {
                filter: String::new(),
                limit: HISTORY_PAGE,
                offset: 0,
            })
            .await?;
        let filter = self.filter();
        Ok(plays
            .into_iter()
            .filter(|recorded| filter.allows_playing(&recorded.play.to_track()))
            .map(|recorded| {
                self.cache.remember(vec![recorded.play.to_track()]);
                HistoryEntry::from(recorded)
            })
            .collect())
    }

    /// A track's lyrics. A track with none comes back with an empty `lines`, which is a
    /// normal answer rather than a failure.
    pub async fn lyrics(&self, track_id: String) -> Result<Lyrics, FacadeError> {
        let lyrics = self
            .services
            .lyrics
            .lyrics(TrackId::new(track_id.clone()))
            .await?;
        Ok(Lyrics::from_core(track_id, lyrics))
    }

    /// The Android/desktop track menu's "Add to playlist": appends `track_ids`, in
    /// order, to the end of `playlist_id`. Takes raw ids rather than already-loaded
    /// `Track`s, unlike [`Core::enqueue`], because a shell's "Add to playlist" sheet
    /// only ever has the one track the menu was opened on.
    pub async fn add_tracks_to_playlist(
        &self,
        playlist_id: String,
        track_ids: Vec<String>,
    ) -> Result<(), FacadeError> {
        self.services
            .library
            .add_tracks_to_playlist(
                PlaylistId::new(playlist_id),
                track_ids.into_iter().map(TrackId::new).collect(),
            )
            .await?;
        Ok(())
    }

    pub async fn set_favorite(&self, track_id: String, favorite: bool) -> Result<(), FacadeError> {
        let id = TrackId::new(track_id);
        if favorite {
            self.services.library.add_favorite_track(id).await?;
        } else {
            self.services.library.remove_favorite_track(id).await?;
        }
        Ok(())
    }

    /// Remembers a list without applying the playable filter — what search needs.
    fn remembered(&self, tracks: Vec<app_core::Track>) -> Vec<Track> {
        self.cache
            .remember(tracks)
            .into_iter()
            .map(Track::from)
            .collect()
    }

    fn playable_dto(&self, tracks: Vec<app_core::Track>) -> Vec<Track> {
        self.playable(tracks).into_iter().map(Track::from).collect()
    }
}

fn is_ai(item: &app_core::HomeItem) -> bool {
    match item {
        app_core::HomeItem::Album(album) => album.ai,
        app_core::HomeItem::Playlist(_) | app_core::HomeItem::Artist(_) => false,
    }
}

fn home_item(item: app_core::HomeItem) -> HomeItem {
    match item {
        app_core::HomeItem::Album(album) => HomeItem::Album {
            album: album.into(),
        },
        app_core::HomeItem::Playlist(playlist) => HomeItem::Playlist {
            playlist: playlist.into(),
        },
        app_core::HomeItem::Artist(artist) => HomeItem::Artist {
            artist: artist.into(),
        },
    }
}
