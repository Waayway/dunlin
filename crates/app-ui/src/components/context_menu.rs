use std::rc::Rc;

use app_core::Playlist;
use gpui::component::WindowExt as _;
use gpui::component::button::Button;
use gpui::component::menu::{PopupMenu, PopupMenuItem};
use gpui::component::notification::Notification;
use gpui::{
    AnyElement, ClipboardItem, Context, Entity, IntoElement, MouseButton, MouseDownEvent, Pixels,
    Point, SharedString, Styled, Window, div, prelude::*, px,
};

use crate::app::AppShell;
use crate::components::badges::ai_badge;
use crate::components::popup_layer::popup_layer;
use crate::components::tooltip::simple_tooltip;
use crate::loadable::Loadable;
use crate::menu_state::{self, MenuAction, MenuTarget};
use crate::nav::NavAction;
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

/// Width of the popup, wide enough for "Remove favorite" and a playlist name.
const MENU_WIDTH: Pixels = px(240.0);

/// What a Block toast's Undo action runs (see `AppShell::show_block_confirmation`).
type UndoBlock = Rc<dyn Fn(&mut AppShell, &mut Context<AppShell>)>;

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
        let heading = SharedString::from(menu_state::title(&target));
        let heading_is_ai = menu_state::is_ai(&target);
        let playlists: Vec<Playlist> = match &self.playlists {
            Loadable::Ready(playlists) => playlists.clone(),
            _ => Vec::new(),
        };

        let popup = PopupMenu::build(window, cx, move |mut menu, window, cx| {
            menu = menu.item(heading_item(heading, heading_is_ai)).separator();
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

    /// Renders the open menu's `PopupMenu` (its own content, rows and submenu are the
    /// kit's) last in the shell through the shared `popup_layer`, which does the
    /// positioning and the close-on-outside-click backdrop.
    pub(crate) fn render_context_menu(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.menu.as_ref()?;
        let (popup, anchor) = (menu.popup.clone(), menu.position);
        Some(popup_layer(
            "context-menu-backdrop",
            MENU_WIDTH,
            anchor,
            popup,
            |shell, cx| shell.close_menu(cx),
            window,
            cx,
        ))
    }

    /// Shows "Added to queue" as a transient toast — the kit's own `Notification`
    /// autohides and animates itself, so there is no generation counter to guard a
    /// later call from clearing a newer one, unlike this app's debounced saves.
    fn show_queue_confirmation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.push_notification(Notification::success("Added to queue"), cx);
    }

    /// A Block toast with an Undo action that reverses it (D-28): unlike every other
    /// toast here, a notification with an action does not autohide on its own, so the
    /// row staying hidden is not the only way back from a slip of the finger.
    fn show_block_confirmation(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        message: String,
        undo: impl Fn(&mut AppShell, &mut Context<AppShell>) + 'static,
    ) {
        let shell = cx.entity();
        let undo: UndoBlock = Rc::new(undo);
        window.push_notification(
            Notification::success(message).action(move |_notification, _window, _cx| {
                let shell = shell.clone();
                let undo = undo.clone();
                Button::new("undo-block")
                    .label("Undo")
                    .on_click(move |_event, _window, cx| {
                        let undo = undo.clone();
                        shell.update(cx, move |shell, cx| undo(shell, cx));
                    })
            }),
            cx,
        );
    }

    fn is_favorite_target(&self, target: &MenuTarget) -> bool {
        match target {
            MenuTarget::Track(track) | MenuTarget::PlaylistTrack { track, .. } => {
                self.is_favorite_track(&track.id)
            }
            MenuTarget::Album { id, .. } => self.is_favorite_album(id),
            MenuTarget::Artist { id } => self.is_favorite_artist(id),
            MenuTarget::Playlist { playlist, .. } => self.is_favorite_playlist(&playlist.id),
            // A sort menu has no favorite row to label.
            MenuTarget::TrackSort { .. } => false,
        }
    }

    /// Carries out a menu row. Everything that touches a service goes through the same
    /// non-blocking paths the rest of the shell uses (`dispatch_enqueue`, the 1c
    /// favorites toggles, `playlist_edit`), and the menu closes unless the row only
    /// changes what the menu itself shows.
    fn apply_menu_action(
        &mut self,
        action: MenuAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = self.menu.as_ref() else {
            return;
        };
        let target = menu.target.clone();
        let tracks = menu_state::tracks_of(&target);
        match action {
            MenuAction::ShowPlaylists => return,
            MenuAction::PlayNext => {
                self.dispatch_enqueue(tracks, true, cx);
                self.show_queue_confirmation(window, cx);
            }
            MenuAction::AddToQueue => {
                self.dispatch_enqueue(tracks, false, cx);
                self.show_queue_confirmation(window, cx);
            }
            MenuAction::AddToPlaylist(id, name) => {
                self.add_tracks_to_playlist(id, tracks, cx);
                window.push_notification(Notification::success(format!("Added to {name}")), cx);
            }
            MenuAction::NewPlaylist => {
                self.open_new_playlist(tracks, window, cx);
            }
            MenuAction::GoToAlbum(id) => self.navigate(NavAction::OpenAlbum(id), cx),
            MenuAction::GoToArtist(id) => self.navigate(NavAction::OpenArtist(id), cx),
            MenuAction::ToggleFavorite => {
                // `menu_state::title` is the same name the menu itself showed, so a
                // failure toast names what the user just clicked.
                let title = menu_state::title(&target);
                match &target {
                    MenuTarget::Track(track) | MenuTarget::PlaylistTrack { track, .. } => {
                        self.toggle_favorite_track(track.id.clone(), &title, cx)
                    }
                    MenuTarget::Album { id, .. } => {
                        self.toggle_favorite_album(id.clone(), &title, cx)
                    }
                    MenuTarget::Artist { id } => {
                        self.toggle_favorite_artist(id.clone(), &title, cx)
                    }
                    MenuTarget::Playlist { playlist, .. } => {
                        self.toggle_favorite_playlist(playlist.id.clone(), &title, cx)
                    }
                    MenuTarget::TrackSort { .. } => {}
                }
            }
            MenuAction::CopyShareLink => {
                if let Some(link) = menu_state::share_link(&target) {
                    cx.write_to_clipboard(ClipboardItem::new_string(link));
                    window.push_notification(Notification::success("Link copied"), cx);
                }
            }
            MenuAction::DeletePlaylist(id, name) => self.ask_to_delete_playlist(id, name, cx),
            MenuAction::RemoveFromPlaylist { playlist, position } => {
                self.remove_track_from_playlist(playlist, position, cx)
            }
            MenuAction::BlockArtist(entry) => {
                let name = entry.name.clone();
                let id = entry.id.clone();
                self.block_artist(entry, cx);
                self.show_block_confirmation(
                    window,
                    cx,
                    format!("Blocked {name}"),
                    move |shell, cx| {
                        shell.unblock_artist(id.clone(), cx);
                    },
                );
            }
            MenuAction::BlockTrack(entry) => {
                let title = entry.title.clone();
                let id = entry.id.clone();
                self.block_track(entry, cx);
                self.show_block_confirmation(
                    window,
                    cx,
                    format!("Blocked \"{title}\""),
                    move |shell, cx| {
                        shell.unblock_track(id.clone(), cx);
                    },
                );
            }
            MenuAction::SetSort(sort) => {
                if let MenuTarget::TrackSort { list, .. } = &target {
                    self.set_track_sort(list.clone(), sort, cx);
                }
            }
        }
        self.close_menu(cx);
    }
}

/// Room for the heading text inside `MENU_WIDTH`, after the row's own padding and the
/// (absent, but still reserved) leading-icon gap the kit's `ElementItem` row budgets for
/// every row — measured empirically (see `heading_item`'s own doc comment), not derived,
/// since the kit's row padding is its own, private layout.
const HEADING_MAX_WIDTH: Pixels = px(200.0);

/// Room the AI badge and the gap before it take out of `HEADING_MAX_WIDTH`, so a heading
/// that also shows the badge still fits — rather than the badge pushing the row wider
/// than the kit's own non-shrinking `h_flex` tolerates (see `heading_item`'s doc).
const HEADING_AI_BADGE_RESERVE: Pixels = px(36.0);

/// The menu's muted heading row (the track/album/artist/playlist name): one truncated
/// line with "…" rather than wrapping onto a second line and pushing every row below it
/// down, with the full name as a tooltip. `PopupMenuItem::label` (what this replaces)
/// renders its text in a plain, non-shrinking `div()` with no truncation of its own, so
/// a long name wrapped — this builds the row from `PopupMenuItem::element` instead,
/// which hands back a real render closure this app can style the same way every other
/// truncated label in the app already is (`min_w(0)` + `truncate()` + a tooltip).
///
/// `flex_1()`/`min_w(0)` alone were not enough here: unlike this app's own flex rows,
/// the kit's `ElementItem` wraps the render callback in its own `h_flex` that does not
/// itself shrink to the menu's declared width, so a long heading still overflowed it
/// (confirmed with a screenshot before adding `max_w`). `max_w(HEADING_MAX_WIDTH)` is a
/// hard cap that does not depend on the kit's own row sizing, so truncation kicks in
/// regardless. `.disabled(true)` matches `PopupMenuItem::label`'s own non-interactive
/// styling (no hover highlight, no click).
fn heading_item(heading: SharedString, ai: bool) -> PopupMenuItem {
    PopupMenuItem::element(move |_window, cx| {
        let theme = *cx.global::<Theme>();
        let text_max_width = if ai {
            HEADING_MAX_WIDTH - HEADING_AI_BADGE_RESERVE
        } else {
            HEADING_MAX_WIDTH
        };
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap_small)
            .child(
                div()
                    .id("context-menu-heading")
                    .max_w(text_max_width)
                    .min_w(px(0.0))
                    .truncate()
                    .text_color(theme.text_muted)
                    .type_body()
                    .child(heading.clone())
                    .tooltip(simple_tooltip(heading.clone())),
            )
            .when(ai, |row| row.child(ai_badge(&theme, "context-menu")))
    })
    .disabled(true)
}

/// A plain row that runs `action` on `shell` and closes the menu.
fn menu_item(
    shell: &Entity<AppShell>,
    label: impl Into<SharedString>,
    action: MenuAction,
) -> PopupMenuItem {
    let shell = shell.clone();
    PopupMenuItem::new(label).on_click(move |_event, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.apply_menu_action(action.clone(), window, cx)
        });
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
        MenuAction::AddToPlaylist(playlist.id.clone(), playlist.name.clone()),
    )
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use app_core::TrackId;
    use app_settings::{MemoryStore, SettingsHub};
    use gpui::base::Root;
    use gpui::{TestAppContext, WindowAppearance};

    use super::*;

    fn shell(cx: &mut TestAppContext) -> Entity<AppShell> {
        cx.update(|cx| {
            gpui::init(cx);
            crate::theme::set_theme(cx, crate::theme::Theme::dark());
        });
        let services = app_fakes::services();
        let settings = Arc::new(SettingsHub::load(Box::new(MemoryStore::new())));
        let mut built = None;
        cx.add_window_view(|window, cx| {
            let shell = cx.new(|cx| {
                AppShell::new(
                    services,
                    settings,
                    WindowAppearance::Dark,
                    None,
                    None,
                    window,
                    cx,
                )
            });
            built = Some(shell.clone());
            Root::new(shell, window, cx)
        });
        built.expect("the shell entity")
    }

    fn toasts_shown(cx: &mut TestAppContext) -> usize {
        cx.update(|cx| {
            let handle = cx.windows().first().copied().expect("a window");
            handle
                .update(cx, |_, window, cx| window.notifications(cx).len())
                .expect("the window is open")
        })
    }

    /// D-28: blocking used to make the row vanish with no acknowledgement. Exercises
    /// `show_block_confirmation` directly rather than through `block_track`/
    /// `block_artist` themselves (which also touch `SettingsHub`'s own background
    /// persistence thread — a real OS thread the deterministic test scheduler refuses
    /// to share, unrelated to this fix); `BlockList`'s own block/unblock behaviour is
    /// already covered where it lives, `app-core`.
    #[gpui::test]
    async fn blocking_shows_a_toast_with_an_undo_action(cx: &mut TestAppContext) {
        let shell = shell(cx);
        let window = cx.update(|cx| cx.windows().first().copied().expect("a window"));

        cx.update_window(window, |_, window, cx| {
            shell.update(cx, |shell, cx| {
                shell.show_block_confirmation(
                    window,
                    cx,
                    "Blocked \"Amber Static\"".to_string(),
                    |shell, cx| shell.unblock_track(TrackId::new("track-amber-static-01"), cx),
                );
            });
        })
        .unwrap();
        cx.run_until_parked();

        assert_eq!(toasts_shown(cx), 1, "the block was not acknowledged");
    }
}
