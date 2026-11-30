use app_core::{ArtistId, BlockedArtist, BlockedTrack, TrackId};
use gpui::Context;

use crate::app::AppShell;
use crate::loadable::Loadable;
use crate::nav::Route;

impl AppShell {
    /// Blocks an artist and refreshes what is on screen, so the rows that just became
    /// hidden go away now rather than the next time the page is opened.
    pub(crate) fn block_artist(&mut self, entry: BlockedArtist, cx: &mut Context<Self>) {
        self.edit_settings(move |settings| settings.block_artist(entry), cx);
        self.reload_filtered_views(cx);
    }

    pub(crate) fn block_track(&mut self, entry: BlockedTrack, cx: &mut Context<Self>) {
        self.edit_settings(move |settings| settings.block_track(entry), cx);
        self.reload_filtered_views(cx);
    }

    pub(crate) fn unblock_artist(&mut self, id: ArtistId, cx: &mut Context<Self>) {
        self.edit_settings(move |settings| settings.unblock_artist(&id), cx);
        self.reload_filtered_views(cx);
    }

    pub(crate) fn unblock_track(&mut self, id: TrackId, cx: &mut Context<Self>) {
        self.edit_settings(move |settings| settings.unblock_track(&id), cx);
        self.reload_filtered_views(cx);
    }

    /// Re-asks the catalog for everything the filter could have changed. `edit_settings`
    /// has already pushed the new filter into `Services::filter`, so these loads come
    /// back filtered; the home page reloads lazily on its next render, the detail pages
    /// are re-requested here because they only load on navigation.
    pub(crate) fn reload_filtered_views(&mut self, cx: &mut Context<Self>) {
        self.home = Loadable::NotRequested;
        match self.route().clone() {
            Route::Album(id) => self.load_album(id, cx),
            Route::Artist(id) => self.load_artist(id, cx),
            Route::Playlist(id) => self.load_playlist(id, cx),
            Route::Search => self.trigger_search(cx),
            Route::Home
            | Route::Collection
            | Route::Queue
            | Route::Lyrics
            | Route::History
            | Route::Activity
            | Route::Settings
            | Route::NowPlaying => {}
        }
        cx.notify();
    }
}
