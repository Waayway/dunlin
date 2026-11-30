use crate::clean_version::{prefer_clean_albums, prefer_clean_tracks};
use crate::{Album, Artist, BlockList, HomeItem, HomeSection, Track};

/// What the catalog is allowed to hand to the rest of the app: the block list plus the
/// "prefer clean album versions" choice.
///
/// Pure, cheap to clone and holds no services, so it can be read on any thread and
/// applied wherever a list of tracks appears — `FilteredCatalog` does it for every
/// catalog call, and the queue/radio work can apply the same object to candidates that
/// never came from `Catalog` at all.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CatalogFilter {
    pub blocked: BlockList,
    pub prefer_clean: bool,
}

impl CatalogFilter {
    /// True when this filter would change nothing, so a caller can skip the work.
    pub fn is_pass_through(&self) -> bool {
        self.blocked.is_empty() && !self.prefer_clean
    }

    pub fn allows_track(&self, track: &Track) -> bool {
        self.blocked.allows_track(track)
    }

    /// Blocked tracks out first, then the clean edition chosen among what is left — in
    /// that order, because a blocked clean edition must not keep its explicit twin
    /// hidden as well.
    pub fn tracks(&self, tracks: Vec<Track>) -> Vec<Track> {
        let kept: Vec<Track> = tracks
            .into_iter()
            .filter(|track| self.blocked.allows_track(track))
            .collect();
        if self.prefer_clean {
            prefer_clean_tracks(kept)
        } else {
            kept
        }
    }

    pub fn albums(&self, albums: Vec<Album>) -> Vec<Album> {
        let kept: Vec<Album> = albums
            .into_iter()
            .filter(|album| self.blocked.allows_album(album))
            .collect();
        if self.prefer_clean {
            prefer_clean_albums(kept)
        } else {
            kept
        }
    }

    pub fn artists(&self, artists: Vec<Artist>) -> Vec<Artist> {
        artists
            .into_iter()
            .filter(|artist| self.blocked.allows_artist(artist))
            .collect()
    }

    /// Home shelves, item by item. A shelf that ends up empty is dropped rather than
    /// left as a title with nothing under it.
    pub fn home(&self, sections: Vec<HomeSection>) -> Vec<HomeSection> {
        sections
            .into_iter()
            .filter_map(|section| {
                let items: Vec<HomeItem> = section
                    .items
                    .into_iter()
                    .filter(|item| match item {
                        HomeItem::Album(album) => self.blocked.allows_album(album),
                        HomeItem::Artist(artist) => self.blocked.allows_artist(artist),
                        HomeItem::Playlist(_) => true,
                    })
                    .collect();
                (!items.is_empty()).then_some(HomeSection {
                    title: section.title,
                    items,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_fixtures::{album, artist, track};
    use crate::{ArtistId, TrackId};

    fn blocking(artists: &[&str], tracks: &[&str]) -> CatalogFilter {
        CatalogFilter {
            blocked: BlockList::new(
                artists.iter().map(|id| ArtistId::new(*id)),
                tracks.iter().map(|id| TrackId::new(*id)),
            ),
            prefer_clean: false,
        }
    }

    #[test]
    fn the_default_filter_changes_nothing() {
        let filter = CatalogFilter::default();
        assert!(filter.is_pass_through());
        let tracks = vec![track("t1", "Sea Fog", "a1", true)];
        assert_eq!(filter.tracks(tracks.clone()), tracks);
    }

    #[test]
    fn blocked_tracks_and_artists_never_appear() {
        let filter = blocking(&["a2"], &["t1"]);
        let kept = filter.tracks(vec![
            track("t1", "Sea Fog", "a1", false),
            track("t2", "Harbor Lights", "a2", false),
            track("t3", "Drift Home", "a1", false),
        ]);
        let ids: Vec<_> = kept.iter().map(|t| t.id.as_str().to_string()).collect();
        assert_eq!(ids, vec!["t3"]);
    }

    #[test]
    fn unblocking_restores_the_hidden_tracks() {
        let mut filter = blocking(&["a2"], &["t1"]);
        let all = vec![
            track("t1", "Sea Fog", "a1", false),
            track("t2", "Harbor Lights", "a2", false),
        ];
        assert!(filter.tracks(all.clone()).is_empty());
        filter.blocked.unblock_track(&TrackId::new("t1"));
        filter.blocked.unblock_artist(&ArtistId::new("a2"));
        assert_eq!(filter.tracks(all.clone()), all);
        assert!(filter.is_pass_through());
    }

    #[test]
    fn a_blocked_clean_edition_does_not_hide_its_explicit_twin() {
        let filter = CatalogFilter {
            blocked: BlockList::new([], [TrackId::new("t-clean")]),
            prefer_clean: true,
        };
        let kept = filter.tracks(vec![
            track("t-clean", "Sea Fog", "a1", false),
            track("t-explicit", "Sea Fog (Explicit)", "a1", true),
        ]);
        let ids: Vec<_> = kept.iter().map(|t| t.id.as_str().to_string()).collect();
        assert_eq!(
            ids,
            vec!["t-explicit"],
            "with the clean one blocked the explicit one is all that is left"
        );
    }

    #[test]
    fn albums_and_artists_of_a_blocked_artist_are_hidden() {
        let filter = blocking(&["a2"], &[]);
        assert_eq!(
            filter
                .albums(vec![
                    album("al1", "Tide Lines", "a1", false),
                    album("al2", "Dust", "a2", false),
                ])
                .len(),
            1
        );
        assert!(
            filter
                .artists(vec![artist("a2", "Dustbowl Radio")])
                .is_empty()
        );
    }

    #[test]
    fn a_home_shelf_left_empty_by_the_filter_is_dropped() {
        let filter = blocking(&["a2"], &[]);
        let sections = vec![
            HomeSection {
                title: "New releases".to_string(),
                items: vec![
                    HomeItem::Album(album("al1", "Tide Lines", "a1", false)),
                    HomeItem::Album(album("al2", "Dust", "a2", false)),
                ],
            },
            HomeSection {
                title: "Blocked only".to_string(),
                items: vec![HomeItem::Artist(artist("a2", "Dustbowl Radio"))],
            },
        ];
        let kept = filter.home(sections);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].title, "New releases");
        assert_eq!(kept[0].items.len(), 1);
    }
}
