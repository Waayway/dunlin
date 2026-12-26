//! The right-click menu on whatever is playing — the player bar's now-playing block and
//! the Now Playing view's cover/title block both open it from here.

use app_core::PlayerState;
use gpui::{Context, Pixels, Point, Window};

use crate::app::AppShell;
use crate::menu_state::MenuTarget;

/// The context-menu target for the playing track: the very same `MenuTarget::Track` a
/// row in any list builds (`components/track_row.rs`), so the player bar and the Now
/// Playing view show *the* track menu from `menu_state` rather than a second one.
///
/// Every row that menu grows for a track is right for the playing track as well:
/// "Play next"/"Add to queue" queue it again (TIDAL's own clients allow that too, and
/// the queue page already renders the same track twice happily), "Go to album"/"Go to
/// artist" and "Copy share link" are pure navigation, and "Add to My Collection"/
/// "Remove from My Collection" reads the same favorites cache the bar's own heart does.
/// The one row that
/// would not apply, removing a track from the queue, is not a menu row anywhere in this
/// app: the queue page does that with its own trailing buttons per row
/// (`pages/queue.rs`), not through `MenuAction`, so nothing has to be filtered out here.
///
/// `None` with nothing playing, so a right-click cannot flash an empty menu open.
pub(crate) fn current_track_target(state: &PlayerState) -> Option<MenuTarget> {
    state.current_track().cloned().map(MenuTarget::Track)
}

impl AppShell {
    /// Opens the track menu on the playing track at `position`, reusing `open_menu`
    /// whole — including its placement (`anchored().snap_to_window_with_margin`, which
    /// flips the menu up off the bottom edge the player bar sits on) and its heading,
    /// which `menu_state::title` already renders as one truncated line. Does nothing
    /// with nothing playing.
    pub(crate) fn open_current_track_menu(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(target) = current_track_target(&self.services.player.state()) else {
            return;
        };
        self.open_menu(target, position, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use app_core::{AlbumId, ArtistId, Quality, Track, TrackDuration, TrackId};

    use crate::menu_state::{self, MenuAction};

    use super::*;

    fn track(id: &str, title: &str) -> Track {
        Track {
            meta: Default::default(),
            id: TrackId::new(id),
            title: title.to_string(),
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

    fn playing(state_track: Track) -> PlayerState {
        PlayerState {
            queue: vec![state_track],
            queue_index: Some(0),
            ..PlayerState::default()
        }
    }

    #[test]
    fn the_target_is_the_playing_track_itself() {
        let state = playing(track("track-1", "Static Bloom"));
        assert_eq!(
            current_track_target(&state),
            Some(MenuTarget::Track(track("track-1", "Static Bloom")))
        );
    }

    #[test]
    fn a_playing_user_queue_track_wins_over_the_context_track() {
        // `PlayerState::current_track` prefers the user-queue track; the menu must act
        // on what is actually playing, which is what the bar is showing.
        let state = PlayerState {
            current_user_track: Some(track("track-9", "Side Channel")),
            ..playing(track("track-1", "Static Bloom"))
        };
        assert_eq!(
            current_track_target(&state),
            Some(MenuTarget::Track(track("track-9", "Side Channel")))
        );
    }

    #[test]
    fn nothing_playing_has_no_target_at_all() {
        // What keeps the right-click from opening an empty menu on an idle player.
        assert_eq!(current_track_target(&PlayerState::default()), None);
    }

    #[test]
    fn the_playing_track_s_menu_is_the_same_entry_set_a_list_row_gets() {
        let state = playing(track("track-1", "Static Bloom"));
        let Some(target) = current_track_target(&state) else {
            panic!("a playing track must have a menu target");
        };
        let actions: Vec<MenuAction> = menu_state::items(&target, false)
            .into_iter()
            .map(|item| item.action)
            .collect();
        assert_eq!(
            actions,
            vec![
                MenuAction::PlayNext,
                MenuAction::AddToQueue,
                MenuAction::ShowPlaylists,
                MenuAction::GoToAlbum(AlbumId::new("album-1")),
                MenuAction::GoToArtist(ArtistId::new("artist-1")),
                MenuAction::ToggleFavorite,
                MenuAction::CopyShareLink,
                MenuAction::BlockTrack(app_core::BlockedTrack {
                    id: TrackId::new("track-1"),
                    title: "Static Bloom".to_string(),
                    artist_name: "Nova Fenwick".to_string(),
                }),
                MenuAction::BlockArtist(app_core::BlockedArtist {
                    id: ArtistId::new("artist-1"),
                    name: "Nova Fenwick".to_string(),
                }),
            ]
        );
        // Nothing playlist-only leaks in, and the heading is the track's own title,
        // which `open_menu` renders as one truncated line like every other menu's.
        assert!(
            !actions
                .iter()
                .any(|action| matches!(action, MenuAction::DeletePlaylist(..)))
        );
        assert_eq!(menu_state::title(&target), "Static Bloom");
    }

    #[test]
    fn the_favorite_row_follows_the_cache_for_the_playing_track_too() {
        let state = playing(track("track-1", "Static Bloom"));
        let Some(target) = current_track_target(&state) else {
            panic!("a playing track must have a menu target");
        };
        let labels = |favorite| {
            menu_state::items(&target, favorite)
                .into_iter()
                .map(|item| item.label)
                .collect::<Vec<_>>()
        };
        assert!(labels(false).contains(&"Add to My Collection".to_string()));
        assert!(labels(true).contains(&"Remove from My Collection".to_string()));
    }
}
