use app_core::{AlbumId, ArtistId, PlaylistId};

/// Which page the content area currently shows.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Route {
    #[default]
    Home,
    Search,
    Collection,
    Queue,
    Lyrics,
    History,
    /// Monthly top artists and tracks from the local play history.
    Activity,
    Settings,
    /// The fullscreen Now Playing view: covers the sidebar and the page area, with the
    /// player bar still visible below it (see `app::content_area` and `AppShell::render`).
    NowPlaying,
    Album(AlbumId),
    Artist(ArtistId),
    Playlist(PlaylistId),
}

#[derive(Debug, Clone, PartialEq)]
pub enum NavAction {
    GoHome,
    GoSearch,
    GoCollection,
    GoQueue,
    GoLyrics,
    GoHistory,
    GoActivity,
    GoSettings,
    GoNowPlaying,
    OpenAlbum(AlbumId),
    OpenArtist(ArtistId),
    OpenPlaylist(PlaylistId),
    Back,
    Forward,
}

/// The route a non-history `NavAction` leads to; `None` for `Back`/`Forward`, which
/// `NavHistory::apply` handles itself (it has no single "next route" — it depends on
/// where the cursor already is).
fn route_for(action: &NavAction) -> Option<Route> {
    match action {
        NavAction::GoHome => Some(Route::Home),
        NavAction::GoSearch => Some(Route::Search),
        NavAction::GoCollection => Some(Route::Collection),
        NavAction::GoQueue => Some(Route::Queue),
        NavAction::GoLyrics => Some(Route::Lyrics),
        NavAction::GoHistory => Some(Route::History),
        NavAction::GoActivity => Some(Route::Activity),
        NavAction::GoSettings => Some(Route::Settings),
        NavAction::GoNowPlaying => Some(Route::NowPlaying),
        NavAction::OpenAlbum(id) => Some(Route::Album(id.clone())),
        NavAction::OpenArtist(id) => Some(Route::Artist(id.clone())),
        NavAction::OpenPlaylist(id) => Some(Route::Playlist(id.clone())),
        NavAction::Back | NavAction::Forward => None,
    }
}

/// Browser-style back/forward history over `Route`s: a stack with a cursor. Landing on
/// a genuinely new route (not equal to the current one) truncates anything past the
/// cursor before pushing it, so `Back` then a fresh navigation discards the old
/// "forward" branch instead of leaving a dead end `Forward` could still reach.
#[derive(Debug, Clone, PartialEq)]
pub struct NavHistory {
    stack: Vec<Route>,
    index: usize,
}

impl Default for NavHistory {
    fn default() -> Self {
        Self {
            stack: vec![Route::default()],
            index: 0,
        }
    }
}

impl NavHistory {
    pub fn current(&self) -> &Route {
        &self.stack[self.index]
    }

    pub fn can_go_back(&self) -> bool {
        self.index > 0
    }

    pub fn can_go_forward(&self) -> bool {
        self.index + 1 < self.stack.len()
    }
}

/// Applies `action` to `history`, returning the resulting history.
pub fn reduce(history: &NavHistory, action: NavAction) -> NavHistory {
    let mut next = history.clone();
    match action {
        NavAction::Back => {
            if next.can_go_back() {
                next.index -= 1;
            }
        }
        NavAction::Forward => {
            if next.can_go_forward() {
                next.index += 1;
            }
        }
        other => {
            if let Some(route) = route_for(&other)
                && &route != next.current()
            {
                next.stack.truncate(next.index + 1);
                next.stack.push(route);
                next.index = next.stack.len() - 1;
            }
        }
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_history_starts_on_home() {
        let history = NavHistory::default();
        assert_eq!(history.current(), &Route::Home);
        assert!(!history.can_go_back());
        assert!(!history.can_go_forward());
    }

    #[test]
    fn each_action_lands_on_its_route_regardless_of_starting_point() {
        for start_action in [
            NavAction::GoSearch,
            NavAction::GoCollection,
            NavAction::GoQueue,
            NavAction::GoLyrics,
            NavAction::GoHistory,
            NavAction::GoSettings,
            NavAction::GoNowPlaying,
            NavAction::OpenAlbum(AlbumId::new("x")),
            NavAction::OpenArtist(ArtistId::new("y")),
            NavAction::OpenPlaylist(PlaylistId::new("z")),
        ] {
            let start = reduce(&NavHistory::default(), start_action);
            assert_eq!(reduce(&start, NavAction::GoHome).current(), &Route::Home);
            assert_eq!(
                reduce(&start, NavAction::GoSearch).current(),
                &Route::Search
            );
            assert_eq!(
                reduce(&start, NavAction::GoCollection).current(),
                &Route::Collection
            );
            assert_eq!(reduce(&start, NavAction::GoQueue).current(), &Route::Queue);
            assert_eq!(
                reduce(&start, NavAction::GoLyrics).current(),
                &Route::Lyrics
            );
            assert_eq!(
                reduce(&start, NavAction::GoHistory).current(),
                &Route::History
            );
            assert_eq!(
                reduce(&start, NavAction::GoSettings).current(),
                &Route::Settings
            );
            assert_eq!(
                reduce(&start, NavAction::GoNowPlaying).current(),
                &Route::NowPlaying
            );
        }
    }

    /// The lyrics panel is reached by a button and by `L`, both of which toggle: the
    /// second press is a `Back`, so one entry has to be enough to get out of it.
    #[test]
    fn the_lyrics_panel_is_a_normal_history_entry_that_back_leaves() {
        let history = reduce(&NavHistory::default(), NavAction::GoCollection);
        let history = reduce(&history, NavAction::GoLyrics);
        assert_eq!(history.current(), &Route::Lyrics);

        let history = reduce(&history, NavAction::GoLyrics);
        let history = reduce(&history, NavAction::Back);
        assert_eq!(history.current(), &Route::Collection);
        assert!(history.can_go_forward());
    }

    /// The Now Playing view is reached by the player bar's expand button and by `F`,
    /// both of which toggle: the second press is a `Back`, so one entry has to be
    /// enough to get out of it — same shape as the lyrics panel above.
    #[test]
    fn the_now_playing_view_is_a_normal_history_entry_that_back_leaves() {
        let history = reduce(&NavHistory::default(), NavAction::GoCollection);
        let history = reduce(&history, NavAction::GoNowPlaying);
        assert_eq!(history.current(), &Route::NowPlaying);

        let history = reduce(&history, NavAction::GoNowPlaying);
        let history = reduce(&history, NavAction::Back);
        assert_eq!(history.current(), &Route::Collection);
        assert!(history.can_go_forward());
    }

    #[test]
    fn the_queue_is_a_normal_history_entry() {
        let history = reduce(&NavHistory::default(), NavAction::GoCollection);
        let history = reduce(&history, NavAction::GoQueue);
        assert_eq!(history.current(), &Route::Queue);

        // Opening the queue twice (the player bar button, then Ctrl+Q) must not stack
        // two entries, so one Back still lands where the user came from.
        let history = reduce(&history, NavAction::GoQueue);
        let history = reduce(&history, NavAction::Back);
        assert_eq!(history.current(), &Route::Collection);
        assert!(history.can_go_forward());
    }

    #[test]
    fn settings_is_a_normal_history_entry() {
        let history = reduce(&NavHistory::default(), NavAction::GoCollection);
        let history = reduce(&history, NavAction::GoSettings);
        assert_eq!(history.current(), &Route::Settings);

        // Ctrl+, twice must not stack two entries, so one Back still goes where the
        // user came from (same rule the queue page follows).
        let history = reduce(&history, NavAction::GoSettings);
        let history = reduce(&history, NavAction::Back);
        assert_eq!(history.current(), &Route::Collection);
        assert!(history.can_go_forward());
    }

    #[test]
    fn open_actions_carry_their_id() {
        let album = AlbumId::new("album-amber-static");
        assert_eq!(
            reduce(&NavHistory::default(), NavAction::OpenAlbum(album.clone())).current(),
            &Route::Album(album)
        );
        let artist = ArtistId::new("artist-dustbowl-radio");
        assert_eq!(
            reduce(
                &NavHistory::default(),
                NavAction::OpenArtist(artist.clone())
            )
            .current(),
            &Route::Artist(artist)
        );
        let playlist = PlaylistId::new("playlist-deep-focus");
        assert_eq!(
            reduce(
                &NavHistory::default(),
                NavAction::OpenPlaylist(playlist.clone())
            )
            .current(),
            &Route::Playlist(playlist)
        );
    }

    #[test]
    fn back_then_forward_round_trips() {
        let history = NavHistory::default();
        let history = reduce(&history, NavAction::GoSearch);
        let history = reduce(&history, NavAction::GoCollection);
        assert_eq!(history.current(), &Route::Collection);

        let history = reduce(&history, NavAction::Back);
        assert_eq!(history.current(), &Route::Search);
        assert!(history.can_go_back());
        assert!(history.can_go_forward());

        let history = reduce(&history, NavAction::Back);
        assert_eq!(history.current(), &Route::Home);
        assert!(!history.can_go_back());

        let history = reduce(&history, NavAction::Forward);
        assert_eq!(history.current(), &Route::Search);
        let history = reduce(&history, NavAction::Forward);
        assert_eq!(history.current(), &Route::Collection);
        assert!(!history.can_go_forward());
    }

    #[test]
    fn back_is_a_no_op_at_the_start_of_history() {
        let history = reduce(&NavHistory::default(), NavAction::Back);
        assert_eq!(history.current(), &Route::Home);
    }

    #[test]
    fn forward_is_a_no_op_at_the_end_of_history() {
        let history = reduce(&NavHistory::default(), NavAction::Forward);
        assert_eq!(history.current(), &Route::Home);
    }

    #[test]
    fn a_fresh_navigation_after_back_discards_the_old_forward_branch() {
        let history = NavHistory::default();
        let history = reduce(&history, NavAction::GoSearch);
        let history = reduce(&history, NavAction::Back);
        assert!(history.can_go_forward());

        let history = reduce(&history, NavAction::GoCollection);
        assert!(!history.can_go_forward());
        assert_eq!(history.current(), &Route::Collection);

        let history = reduce(&history, NavAction::Back);
        assert_eq!(history.current(), &Route::Home);
    }

    #[test]
    fn navigating_to_the_same_route_again_does_not_grow_history() {
        let history = NavHistory::default();
        let once = reduce(&history, NavAction::OpenAlbum(AlbumId::new("a")));
        let twice = reduce(&once, NavAction::OpenAlbum(AlbumId::new("a")));
        assert_eq!(once, twice);
        assert!(!twice.can_go_forward());
        let back = reduce(&twice, NavAction::Back);
        assert_eq!(back.current(), &Route::Home);
    }
}
