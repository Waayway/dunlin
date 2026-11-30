use app_actions::ActionContext;
use app_catalog::{TrackListId, TrackListKind};
use app_core::LoginState;

use crate::app::AppShell;
use crate::history_state::HistoryTab;
use crate::nav::Route;
use crate::pages::collection::CollectionTab;

impl AppShell {
    /// The snapshot `app-actions` reads: everything its enabled-predicates and its
    /// argument lists need, gathered in one place.
    ///
    /// Read fresh every time (per keystroke, per palette render) rather than cached: the
    /// player is the single source of truth for what is playing — MPRIS can change it —
    /// and the settings hub for the rest.
    pub(crate) fn action_context(&self) -> ActionContext {
        let player = self.services.player.state();
        let settings = self.settings.current();
        ActionContext {
            logged_in: matches!(self.services.session.state(), LoginState::LoggedIn { .. }),
            has_track: player.current_track().is_some(),
            queue_len: player.remaining_count(),
            can_go_back: self.nav.can_go_back(),
            can_go_forward: self.nav.can_go_forward(),
            sort_list: self.sort_target().map(|(_, kind)| kind),
            sort: self
                .sort_target()
                .map(|(list, _)| self.track_sort(&list))
                .unwrap_or_default(),
            shuffle: player.shuffle,
            repeat: player.repeat,
            speed: player.speed,
            sleep_armed: self.sleep.is_armed(),
            crossfade: settings.crossfade_secs,
            equalizer_preset: settings.equalizer.preset,
            theme: settings.theme,
            allow_ai_tracks: settings.allow_ai_tracks,
            // The user's own bindings, so a palette row's hint is the key that actually
            // works rather than the one the registry ships.
            keys: self.keymap(),
        }
    }

    /// The track list the page in front of the user shows, if it shows a sortable one:
    /// what "Sort this list" sorts, and the same `(kind, list id)` pair the page's own
    /// sort button is built with (`sort_action.rs`), so the two cannot disagree.
    ///
    /// The two tabbed pages only offer it on the tab that is a list rather than a
    /// ranking, exactly as their own sort buttons do.
    pub(crate) fn sort_target(&self) -> Option<(TrackListId, TrackListKind)> {
        match self.route() {
            Route::Album(id) => Some((
                TrackListKind::Album.list_id(id.as_str()),
                TrackListKind::Album,
            )),
            Route::Playlist(id) => Some((
                TrackListKind::Playlist.list_id(id.as_str()),
                TrackListKind::Playlist,
            )),
            Route::Collection if self.collection_tab == CollectionTab::Tracks => Some((
                TrackListKind::Favorites.list_id(""),
                TrackListKind::Favorites,
            )),
            Route::History if self.history_tab == HistoryTab::Recent => {
                Some((TrackListKind::History.list_id(""), TrackListKind::History))
            }
            _ => None,
        }
    }
}
