use std::time::Duration;

use app_core::Playlist;
use gpui::{
    AnyElement, ClipboardItem, Context, IntoElement, MouseButton, MouseDownEvent, Pixels, Point,
    SharedString, Size, Styled, Window, div, prelude::*, px,
};

use crate::app::AppShell;
use crate::components::menu_placement::{menu_max_height, place_menu};
use crate::loadable::Loadable;
use crate::menu_state::{self, MenuAction, MenuTarget};
use crate::nav::NavAction;
use crate::theme::Theme;

/// Width of the popup, wide enough for "Remove favorite" and a playlist name.
const MENU_WIDTH: Pixels = px(240.0);

/// Kept clear between the menu and every window edge — the brief's 8px.
const MENU_MARGIN: Pixels = px(8.0);

/// A rough per-row height (a text line plus `py(gap_small)` above and below), used only
/// to decide *where* the menu should open — see `place_menu`. Overestimating just flips/
/// shifts the menu a touch earlier than strictly necessary; underestimating is still
/// safe, since the rendered box's real height is independently capped by `menu_max_height`
/// regardless of this guess.
const MENU_ROW_HEIGHT: Pixels = px(34.0);

/// How long the "Added to queue" confirmation stays up after a "Play next"/"Add to
/// queue" menu row, once the menu itself has already closed.
const QUEUE_CONFIRMATION_DURATION: Duration = Duration::from_secs(2);

/// An open context menu: what it acts on, where it was opened, and whether the "Add to
/// playlist" submenu has been expanded in place (a nested popup would need anchored
/// overlays; expanding the same panel is both simpler and easier to hit).
pub(crate) struct OpenMenu {
    pub(crate) target: MenuTarget,
    pub(crate) position: Point<Pixels>,
    pub(crate) playlists_open: bool,
}

impl AppShell {
    pub(crate) fn open_menu(
        &mut self,
        target: MenuTarget,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.menu = Some(OpenMenu {
            target,
            position,
            playlists_open: false,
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
                cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                    cx.stop_propagation();
                    this.open_menu(target.clone(), event.position, cx);
                }),
            )
            .child("⋯")
    }

    /// The popup itself, rendered last in the shell so it sits above the page, with a
    /// transparent full-window backdrop that closes it on any outside click.
    ///
    /// Position-aware: opened at the cursor, but shifted left/flipped upward (via the
    /// pure `place_menu`) so it stays fully inside the window with `MENU_MARGIN` to
    /// spare, and capped to `menu_max_height` with its own scrollbar when even that
    /// would not be enough. Recomputed on every render, so opening the playlist submenu
    /// (which can be taller or shorter than the row list it replaced) repositions the
    /// same way a fresh open would.
    pub(crate) fn render_context_menu(
        &mut self,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.menu.as_ref()?;
        let (target, anchor, playlists_open) =
            (menu.target.clone(), menu.position, menu.playlists_open);
        let heading = menu_state::title(&target);
        let rows: Vec<AnyElement> = if playlists_open {
            self.playlist_rows(theme, cx)
        } else {
            menu_state::items(&target, self.is_favorite_target(&target))
                .into_iter()
                .enumerate()
                .map(|(index, item)| {
                    self.menu_row(
                        theme,
                        &format!("item-{index}"),
                        &item.label,
                        item.action,
                        cx,
                    )
                    .into_any_element()
                })
                .collect()
        };

        let viewport = window.viewport_size();
        let size = estimated_menu_size(theme, rows.len());
        let position = place_menu(anchor, size, viewport, MENU_MARGIN);
        let max_height = menu_max_height(viewport, MENU_MARGIN);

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
                    div()
                        .id("context-menu")
                        .absolute()
                        .left(position.x)
                        .top(position.y)
                        .w(MENU_WIDTH)
                        .max_h(max_height)
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(theme.gap_small)
                        .p(theme.gap_small)
                        .rounded(theme.radius)
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.border)
                        .child(
                            div()
                                .px(theme.gap_small)
                                .text_color(theme.text_muted)
                                .child(heading),
                        )
                        .children(rows),
                )
                .into_any_element(),
        )
    }

    /// The "Add to playlist" submenu: the user's own playlists (the same list the
    /// sidebar shows, from `self.playlists`) plus "New playlist…". Rendered inside the
    /// same positioned panel as the top-level menu rather than a second overlay — so it
    /// is kept inside the window edges by the very same `place_menu` call, re-run
    /// against this view's own (possibly taller or shorter) row count.
    fn playlist_rows(&mut self, theme: &Theme, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let playlists: Vec<Playlist> = match &self.playlists {
            Loadable::Ready(playlists) => playlists.clone(),
            _ => Vec::new(),
        };
        let mut rows = vec![
            self.menu_row(
                theme,
                "new-playlist",
                "New playlist…",
                MenuAction::NewPlaylist,
                cx,
            )
            .into_any_element(),
        ];
        if playlists.is_empty() {
            rows.push(
                div()
                    .px(theme.gap_small)
                    .text_color(theme.text_muted)
                    .child("No playlists yet.")
                    .into_any_element(),
            );
        }
        for playlist in playlists {
            rows.push(
                self.menu_row(
                    theme,
                    &format!("add-to-{}", playlist.id),
                    &playlist.name,
                    MenuAction::AddToPlaylist(playlist.id.clone()),
                    cx,
                )
                .into_any_element(),
            );
        }
        rows
    }

    fn menu_row(
        &mut self,
        theme: &Theme,
        key: &str,
        label: &str,
        action: MenuAction,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id(SharedString::from(format!("menu-row-{key}")))
            .px(theme.gap_small)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .text_color(theme.text)
            .hover(|row| row.bg(theme.surface_hover))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _event, _window, cx| {
                    cx.stop_propagation();
                    this.apply_menu_action(action.clone(), cx);
                }),
            )
            .child(SharedString::from(label.to_string()))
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
            MenuAction::ShowPlaylists => {
                if let Some(menu) = self.menu.as_mut() {
                    menu.playlists_open = true;
                }
                cx.notify();
                return;
            }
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

/// A rough size for a menu showing `row_count` rows plus its heading — see
/// `MENU_ROW_HEIGHT`'s doc comment for why an approximation here is safe. `+1` rows for
/// the heading, `row_count` gaps between them (a `gap_small`-separated column of
/// `row_count + 1` children has `row_count` gaps), plus the outer `p(gap_small)` padding
/// on the top and the bottom.
fn estimated_menu_size(theme: &Theme, row_count: usize) -> Size<Pixels> {
    Size {
        width: MENU_WIDTH,
        height: theme.gap_small * 2
            + MENU_ROW_HEIGHT * (row_count + 1)
            + theme.gap_small * row_count,
    }
}
