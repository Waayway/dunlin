use app_core::{CoreError, PlaylistId, Track, TrackId, error_chain, user_message};
use gpui::{Context, Window};

use crate::app::AppShell;
use crate::loadable::{Loadable, run_through_background};
use crate::nav::{NavAction, Route};

/// The one place a playlist-write `CoreError` becomes the line `playlist_error` shows
/// (D20): a plain line via `user_message`, with the real error and its cause chain
/// kept in the log instead.
fn playlist_failure(err: CoreError) -> String {
    tracing::warn!(
        target: "app_ui::playlist",
        error = %error_chain(&err),
        "a playlist edit failed"
    );
    user_message(&err)
}

/// The new-playlist dialog's state: the tracks to put in the playlist once it exists
/// (empty when the dialog was opened from the sidebar rather than from a track's "Add to
/// playlist" submenu). The title lives in the dialog's `TextInput`, which owns its own
/// text — this struct no longer shadows it.
#[derive(Debug, Clone, Default)]
pub(crate) struct NewPlaylistDraft {
    pub(crate) tracks: Vec<TrackId>,
}

impl AppShell {
    /// Makes the sidebar (and the "Add to playlist" submenu, which reads the same
    /// `playlists` field) reload after a create/delete.
    fn reload_playlists(&mut self, cx: &mut Context<Self>) {
        self.playlists = Loadable::NotRequested;
        cx.notify();
    }

    pub(crate) fn open_new_playlist(
        &mut self,
        tracks: Vec<Track>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.playlist_error = None;
        self.inputs.new_playlist.update(cx, |input, cx| {
            input.clean(window, cx);
        });
        self.new_playlist = Some(NewPlaylistDraft {
            tracks: tracks.into_iter().map(|track| track.id).collect(),
        });
        cx.notify();
    }

    pub(crate) fn cancel_new_playlist(&mut self, cx: &mut Context<Self>) {
        self.new_playlist = None;
        cx.notify();
    }

    /// Creates the playlist and, when the dialog was opened from a track menu, adds
    /// those tracks to it — then reloads the sidebar list. A failure of either step
    /// leaves `playlist_error` set for the error line.
    pub(crate) fn submit_new_playlist(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.new_playlist.take() else {
            return;
        };
        let title = self.inputs.new_playlist.read(cx).value().trim().to_string();
        if title.is_empty() {
            self.playlist_error = Some("A playlist needs a name.".to_string());
            self.new_playlist = Some(draft);
            cx.notify();
            return;
        }
        self.playlist_error = None;
        cx.notify();

        let library = self.services.library.clone();
        let runtime = self.services.background.clone();
        let tracks = draft.tracks;
        let created_title = title.clone();
        cx.spawn(async move |this, cx| {
            let result = run_through_background(runtime, async move {
                let playlist = library.create_playlist(title, String::new(), false).await?;
                if !tracks.is_empty() {
                    library
                        .add_tracks_to_playlist(playlist.id.clone(), tracks)
                        .await?;
                }
                Ok(playlist)
            })
            .await;
            let _ = this.update(cx, |shell, cx| {
                match result {
                    Ok(_) => {
                        shell.reload_playlists(cx);
                        shell.show_success_toast(format!("Created {created_title}"), cx);
                    }
                    Err(err) => shell.playlist_error = Some(playlist_failure(err)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn add_tracks_to_playlist(
        &mut self,
        playlist: PlaylistId,
        tracks: Vec<Track>,
        cx: &mut Context<Self>,
    ) {
        if tracks.is_empty() {
            return;
        }
        self.playlist_error = None;
        let ids: Vec<TrackId> = tracks.into_iter().map(|track| track.id).collect();
        let library = self.services.library.clone();
        let runtime = self.services.background.clone();
        cx.spawn(async move |this, cx| {
            let result = run_through_background(runtime, async move {
                library.add_tracks_to_playlist(playlist, ids).await
            })
            .await;
            let _ = this.update(cx, |shell, cx| {
                match result {
                    // The count in the sidebar (and a playlist page already open)
                    // changed, so re-list rather than guess.
                    Ok(()) => shell.reload_playlists(cx),
                    Err(err) => shell.playlist_error = Some(playlist_failure(err)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Removes one entry of a playlist by position (TIDAL's endpoint is index-based),
    /// then reloads the page showing it.
    pub(crate) fn remove_track_from_playlist(
        &mut self,
        playlist: PlaylistId,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        self.playlist_error = None;
        let library = self.services.library.clone();
        let runtime = self.services.background.clone();
        let reload = playlist.clone();
        cx.spawn(async move |this, cx| {
            let result = run_through_background(runtime, async move {
                library.remove_track_from_playlist(playlist, index).await
            })
            .await;
            let _ = this.update(cx, |shell, cx| {
                match result {
                    Ok(()) => {
                        shell.load_playlist(reload, cx);
                        shell.reload_playlists(cx);
                    }
                    Err(err) => shell.playlist_error = Some(playlist_failure(err)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Deleting is destructive and irreversible on a real account, so it asks first —
    /// `pending_delete` is what the confirmation dialog renders from. Carries the name
    /// along with the id so the dialog can say which playlist, not its id (D-3).
    pub(crate) fn ask_to_delete_playlist(
        &mut self,
        playlist: PlaylistId,
        name: String,
        cx: &mut Context<Self>,
    ) {
        self.playlist_error = None;
        self.pending_delete = Some((playlist, name));
        cx.notify();
    }

    pub(crate) fn cancel_delete_playlist(&mut self, cx: &mut Context<Self>) {
        self.pending_delete = None;
        cx.notify();
    }

    pub(crate) fn confirm_delete_playlist(&mut self, cx: &mut Context<Self>) {
        let Some((playlist, _name)) = self.pending_delete.take() else {
            return;
        };
        cx.notify();
        let library = self.services.library.clone();
        let runtime = self.services.background.clone();
        let to_delete = playlist.clone();
        cx.spawn(async move |this, cx| {
            let result =
                run_through_background(
                    runtime,
                    async move { library.delete_playlist(to_delete).await },
                )
                .await;
            let _ = this.update(cx, |shell, cx| {
                match result {
                    Ok(()) => {
                        shell.reload_playlists(cx);
                        // Its own page cannot show a playlist that no longer exists.
                        if matches!(shell.route(), Route::Playlist(open) if *open == playlist) {
                            shell.navigate(NavAction::GoHome, cx);
                        }
                    }
                    Err(err) => shell.playlist_error = Some(playlist_failure(err)),
                }
                cx.notify();
            });
        })
        .detach();
    }
}
