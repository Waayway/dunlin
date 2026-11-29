use std::time::Duration;

use app_core::Playlist;
use gpui::component::menu::{PopupMenu, PopupMenuItem};
use gpui::{
    AnyElement, ClipboardItem, Context, Entity, IntoElement, MouseButton, MouseDownEvent, Pixels,
    Point, SharedString, Styled, Window, anchored, deferred, div, prelude::*, px,
};

use crate::app::AppShell;
use crate::loadable::Loadable;
use crate::menu_state::{self, MenuAction, MenuTarget};
use crate::nav::NavAction;
use crate::theme::Theme;

/// Width of the popup, wide enough for "Remove favorite" and a playlist name.
const MENU_WIDTH: Pixels = px(240.0);

/// Kept clear between the menu and every window edge — the brief's 8px.
const MENU_MARGIN: Pixels = px(8.0);

/// How long the "Added to queue" confirmation stays up after a "Play next"/"Add to
/// queue" menu row, once the menu itself has already closed.
const QUEUE_CONFIRMATION_DURATION: Duration = Duration::from_secs(2);

/// An open context menu: the kit's own `PopupMenu` (built once, by `open_menu`, so its
/// submenu stays open across a re-render) and where it was clicked open.
///
/// `PopupMenu` is gpui-kit's — not its `ContextMenu` wrapper, which only opens on a
/// right-click or long-press: this app also opens the identical menu from the "..."
/// button's left click, which the kit has no trigger for, so the position-and-overlay
/// plumbing below (`anchored()`/`deferred()`, also what `ContextMenu` uses internally)
/// stays ours. Everything else — rows, hover, the "Add to playlist" submenu and its
/// scrolling, staying inside the window — is the kit's.
pub(crate) struct OpenMenu {
    pub(crate) target: MenuTarget,
    pub(crate) popup: Entity<PopupMenu>,
    pub(crate) position: Point<Pixels>,
}

impl AppShell {
    pub(crate) fn open_menu(
        &mut self,
        target: MenuTarget,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shell = cx.entity();
        let is_favorite = self.is_favorite_target(&target);
        let items = menu_state::items(&target, is_favorite);
        let heading = menu_state::title(&target);
        let playlists: Vec<Playlist> = match &self.playlists {
            Loadable::Ready(playlists) => playlists.clone(),
            _ => Vec::new(),
        };

        let popup = PopupMenu::build(window, cx, move |mut menu, window, cx| {
            menu = menu.label(heading).separator();
            for item in items {
                let action = item.action;
                if action == MenuAction::ShowPlaylists {
                    let shell = shell.clone();
                    let playlists = playlists.clone();
                    menu = menu.submenu(item.label, window, cx, move |mut submenu, _, _| {
                        submenu = submenu.scrollable(true).item(new_playlist_item(&shell));
                        if playlists.is_empty() {
                            submenu = submenu.label("No playlists yet.");
                        }
                        for playlist in &playlists {
                            submenu = submenu.item(playlist_item(&shell, playlist));
                        }
                        submenu
                    });
                } else {
                    menu = menu.item(menu_item(&shell, item.label, action));
                }
            }
            menu
        });

        self.menu = Some(OpenMenu {
            target,
            popup,
            position,
        });
        cx.notify();
    }

    pub(crate) fn close_menu(&mut self, cx: &mut Context<Self>) {
        self.menu = None;
        cx.notify();
    }

    /// The "..." button that opens the same menu a right-click does, for pointers (and
    /// people) who would rather not right-click.
    pub(crate) fn menu_button(
        &mut self,
        theme: &Theme,
        target: MenuTarget,
        key: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id(SharedString::from(format!("menu-{key}")))
            .px(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .text_color(theme.text_muted)
            .hover(|row| row.text_color(theme.text))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_menu(target.clone(), event.position, window, cx);
                }),
            )
            .child("⋯")
    }

    /// Positions the open menu's `PopupMenu` (its own content, rows and submenu are the
    /// kit's) and renders it last in the shell, above the page, with a transparent
    /// full-window backdrop that closes it on any outside click.
    pub(crate) fn render_context_menu(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.menu.as_ref()?;
        let (popup, anchor) = (menu.popup.clone(), menu.position);

        Some(
            div()
                .id("context-menu-backdrop")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _event, _window, cx| this.close_menu(cx)),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _event, _window, cx| this.close_menu(cx)),
                )
                .child(
                    deferred(
                        anchored()
                            .position(anchor)
                            .snap_to_window_with_margin(MENU_MARGIN)
                            .child(div().w(MENU_WIDTH).child(popup)),
                    )
                    .with_priority(1),
                )
                .into_any_element(),
        )
    }

    /// Shows "Added to queue" for `QUEUE_CONFIRMATION_DURATION`, then clears itself —
    /// unless a newer call already bumped the generation, same guard shape as the
    /// settings page's debounced save.
    fn show_queue_confirmation(&mut self, cx: &mut Context<Self>) {
        self.queue_confirmation = Some("Added to queue".to_string());
        self.queue_confirmation_generation += 1;
        let generation = self.queue_confirmation_generation;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(QUEUE_CONFIRMATION_DURATION)
                .await;
            let _ = this.update(cx, |shell, cx| {
                if shell.queue_confirmation_generation == generation {
                    shell.queue_confirmation = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The floating "Added to queue" pill, rendered above the player bar so it is
    /// visible regardless of which page the menu was opened from.
    pub(crate) fn render_queue_confirmation(&mut self, theme: &Theme) -> Option<AnyElement> {
        let message = self.queue_confirmation.clone()?;
        Some(
            div()
                .absolute()
                .bottom(theme.player_bar_height + theme.gap)
                .right(theme.padding)
                .px(theme.gap)
                .py(theme.gap_small)
                .rounded(theme.radius)
                .bg(theme.surface)
                .border_1()
                .border_color(theme.border)
                .text_color(theme.text)
                .child(message)
                .into_any_element(),
        )
    }

    fn is_favorite_target(&self, target: &MenuTarget) -> bool {
        match target {
            MenuTarget::Track(track) => self.is_favorite_track(&track.id),
            MenuTarget::Album { id, .. } => self.is_favorite_album(id),
            MenuTarget::Artist { id } => self.is_favorite_artist(id),
            MenuTarget::Playlist { playlist, .. } => self.is_favorite_playlist(&playlist.id),
        }
    }

    /// Carries out a menu row. Everything that touches a service goes through the same
    /// non-blocking paths the rest of the shell uses (`dispatch_enqueue`, the 1c
    /// favorites toggles, `playlist_edit`), and the menu closes unless the row only
    /// changes what the menu itself shows.
    fn apply_menu_action(&mut self, action: MenuAction, cx: &mut Context<Self>) {
        let Some(menu) = self.menu.as_ref() else {
            return;
        };
        let target = menu.target.clone();
        let tracks = menu_state::tracks_of(&target);
        match action {
            MenuAction::ShowPlaylists => return,
            MenuAction::PlayNext => {
                self.dispatch_enqueue(tracks, true, cx);
                self.show_queue_confirmation(cx);
            }
            MenuAction::AddToQueue => {
                self.dispatch_enqueue(tracks, false, cx);
                self.show_queue_confirmation(cx);
            }
            MenuAction::AddToPlaylist(id) => self.add_tracks_to_playlist(id, tracks, cx),
            MenuAction::NewPlaylist => {
                self.open_new_playlist(tracks, cx);
            }
            MenuAction::GoToAlbum(id) => self.navigate(NavAction::OpenAlbum(id), cx),
            MenuAction::GoToArtist(id) => self.navigate(NavAction::OpenArtist(id), cx),
            MenuAction::ToggleFavorite => match &target {
                MenuTarget::Track(track) => self.toggle_favorite_track(track.id.clone(), cx),
                MenuTarget::Album { id, .. } => self.toggle_favorite_album(id.clone(), cx),
                MenuTarget::Artist { id } => self.toggle_favorite_artist(id.clone(), cx),
                MenuTarget::Playlist { playlist, .. } => {
                    self.toggle_favorite_playlist(playlist.id.clone(), cx)
                }
            },
            MenuAction::CopyShareLink => {
                cx.write_to_clipboard(ClipboardItem::new_string(menu_state::share_link(&target)));
            }
            MenuAction::DeletePlaylist(id) => self.ask_to_delete_playlist(id, cx),
        }
        self.close_menu(cx);
    }
}

/// A plain row that runs `action` on `shell` and closes the menu.
fn menu_item(
    shell: &Entity<AppShell>,
    label: impl Into<SharedString>,
    action: MenuAction,
) -> PopupMenuItem {
    let shell = shell.clone();
    PopupMenuItem::new(label).on_click(move |_event, _window, cx| {
        shell.update(cx, |shell, cx| shell.apply_menu_action(action.clone(), cx));
    })
}

/// The "Add to playlist" submenu's first row, opening the new-playlist dialog with
/// this menu's tracks (`apply_menu_action`'s `NewPlaylist` arm reads them back off
/// `self.menu`, same as every other row).
fn new_playlist_item(shell: &Entity<AppShell>) -> PopupMenuItem {
    menu_item(shell, "New playlist…", MenuAction::NewPlaylist)
}

/// An "Add to playlist" submenu row: a small cover plus the name, unlike the plain-text
/// `menu_item` every other menu entry uses.
fn playlist_item(shell: &Entity<AppShell>, playlist: &Playlist) -> PopupMenuItem {
    menu_item(
        shell,
        playlist.name.clone(),
        MenuAction::AddToPlaylist(playlist.id.clone()),
    )
}
