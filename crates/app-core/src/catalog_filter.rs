use crate::clean_version::{prefer_clean_albums, prefer_clean_tracks};
use crate::{Album, Artist, BlockList, HomeItem, HomeSection, Track};

/// What the catalog is allowed to hand to the rest of the app: the block list, the
/// "prefer clean album versions" choice and whether AI-generated tracks may play (D4).
///
/// Pure, cheap to clone and holds no services, so it can be read on any thread and
/// applied wherever a list of tracks appears — `FilteredCatalog` does it for every
/// catalog call, and the queue/radio work can apply the same object to candidates that
/// never came from `Catalog` at all.
///
/// Two levels, deliberately: [`Self::tracks`] is the **list** filter every catalog call
/// goes through, and [`Self::playable`] adds the AI rule for anything about to be
/// *played* (radio candidates today). D4 is explicit that search must keep showing AI
/// tracks — with their badge — so the AI rule cannot live in the list filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogFilter {
    pub blocked: BlockList,
    pub prefer_clean: bool,
    /// May AI-generated tracks (TIDAL's own `track.ai` label) be played? `false` hides
    /// them from playback — the out-of-the-box choice (D4, owner's answer of
    /// 2026-11-29).
    pub allow_ai: bool,
}

impl Default for CatalogFilter {
    /// Nothing blocked, both editions kept, AI tracks allowed: the *filter's* neutral
    /// state, so a caller that builds one by hand (a test, a fake) filters nothing. The
    /// app's own default comes from `Settings`, where `allow_ai_tracks` starts off.
    fn default() -> Self {
        Self {
            blocked: BlockList::default(),
            prefer_clean: false,
            allow_ai: true,
        }
    }
}

impl CatalogFilter {
    /// True when this filter would change no **list**, so a caller can skip the work.
    /// The AI rule is not part of this: it applies to playback ([`Self::playable`]), not
    /// to what a page shows.
    pub fn is_pass_through(&self) -> bool {
        self.blocked.is_empty() && !self.prefer_clean
    }

    pub fn allows_track(&self, track: &Track) -> bool {
        self.blocked.allows_track(track)
    }

    /// True when this track may be *played*: not blocked, and not an AI-generated track
    /// while AI tracks are off.
    pub fn allows_playing(&self, track: &Track) -> bool {
        self.allows_track(track) && (self.allow_ai || !track.ai)
    }

    /// [`Self::tracks`] for tracks about to be played rather than listed: the same
    /// blocked/clean rules, with AI-generated tracks dropped unless they are allowed.
    /// What `app-radio` applies to every candidate.
    pub fn playable(&self, tracks: Vec<Track>) -> Vec<Track> {
        let kept: Vec<Track> = tracks
            .into_iter()
            .filter(|track| self.allows_playing(track))
            .collect();
        if self.prefer_clean {
            prefer_clean_tracks(kept)
        } else {
            kept
        }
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
            ..CatalogFilter::default()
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

    /// D-1: a screen row's index is not this track's position in the real playlist the
    /// moment a blocked track sits above it, or the owner's chosen sort moves it — the
    /// bug that let "✕" delete the wrong track. `meta.playlist_position` has to survive
    /// both untouched, since `remove_track_from_playlist` reads it, never the row index.
    #[test]
    fn a_blocked_track_above_the_row_does_not_shift_the_survivors_catalog_position() {
        let filter = blocking(&[], &["blocked"]);
        let mut above = track("blocked", "Static", "a1", false);
        above.meta.playlist_position = Some(0);
        let mut target = track("target", "Sea Fog", "a1", false);
        target.meta.playlist_position = Some(1);
        let mut other = track("other", "Drift Home", "a1", false);
        other.meta.playlist_position = Some(2);

        let kept = filter.tracks(vec![above, target, other]);

        // "target" is now screen row 0 (the blocked row above it is gone), but its real
        // position in the playlist TIDAL holds is still 1, not 0.
        assert_eq!(kept[0].id, TrackId::new("target"));
        assert_eq!(kept[0].meta.playlist_position, Some(1));

        // A sort only ever moves rows around (see `app_catalog::sort_in_place`'s own
        // "permutation" guarantee); it does not rebuild them, so the position travels
        // with the track wherever the row ends up.
        let mut resorted = kept;
        resorted.reverse();
        assert_eq!(resorted[1].id, TrackId::new("target"));
        assert_eq!(resorted[1].meta.playlist_position, Some(1));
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
            ..CatalogFilter::default()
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
    fn ai_tracks_are_listed_but_not_playable_while_ai_is_off() {
        let filter = CatalogFilter {
            allow_ai: false,
            ..CatalogFilter::default()
        };
        let mut ai = track("t-ai", "Machine Dream", "a1", false);
        ai.ai = true;
        let human = track("t2", "Sea Fog", "a1", false);
        let both = vec![ai.clone(), human.clone()];

        assert_eq!(
            filter.tracks(both.clone()),
            both,
            "a list (search included) still shows the AI track, with its badge"
        );
        assert_eq!(
            filter.playable(both.clone()),
            vec![human],
            "playback does not get it"
        );
        assert!(!filter.allows_playing(&ai));
    }

    #[test]
    fn allowing_ai_makes_ai_tracks_playable_again() {
        let filter = CatalogFilter::default();
        let mut ai = track("t-ai", "Machine Dream", "a1", false);
        ai.ai = true;
        assert!(filter.allow_ai, "the filter's own default allows them");
        assert!(filter.allows_playing(&ai));
        assert_eq!(filter.playable(vec![ai.clone()]), vec![ai]);
    }

    #[test]
    fn a_blocked_ai_track_is_unplayable_either_way() {
        let filter = blocking(&[], &["t-ai"]);
        let mut ai = track("t-ai", "Machine Dream", "a1", false);
        ai.ai = true;
        assert!(filter.playable(vec![ai]).is_empty());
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
