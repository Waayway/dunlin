use std::time::Duration;

use app_core::Playlist;
use gpui::{
    AnyElement, ClipboardItem, Context, IntoElement, MouseButton, MouseDownEvent, Pixels, Point,
    SharedString, Styled, Window, anchored, deferred, div, prelude::*, px,
};

use crate::app::AppShell;
use crate::components::menu_placement::menu_max_height;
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
    /// Position-aware via gpui's own `anchored()`/`deferred()`: `anchored()` measures
    /// the panel's *real*, laid-out size (not an estimate — an earlier version of this
    /// estimated the height from the row count, which undercounted and still let the
    /// bottom row run off the window) and `snap_to_window_with_margin` slides it back
    /// inside the window — left off the right edge, up off the bottom edge — keeping
    /// `MENU_MARGIN` to spare. `deferred` paints it after the rest of the frame, as an
    /// overlay, with a priority so it sits above ordinary content. `max_h` plus
    /// `overflow_y_scroll` cap a panel taller than the window (many playlists in the
    /// submenu) *before* `anchored` ever measures it, so the capped — not the natural —
    /// height is what gets positioned and nothing is ever asked to place a box taller
    /// than the space it is given.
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

        let max_height = menu_max_height(window.viewport_size(), MENU_MARGIN);

        let panel = div()
            .id("context-menu")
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
            .children(rows);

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
                            .child(panel),
                    )
                    .with_priority(1),
                )
                .into_any_element(),
        )
    }

    /// The "Add to playlist" submenu: the user's own playlists (the same list the
    /// sidebar shows, from `self.playlists`) plus "New playlist…". Rendered inside the
    /// same positioned panel as the top-level menu rather than a second overlay — so it
    /// is kept inside the window edges by the very same `anchored()` placement, re-run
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
            rows.push(self.playlist_menu_row(theme, &playlist, cx));
        }
        rows
    }

    /// An "Add to playlist" submenu row: a small cover plus the name, unlike the
    /// plain-text `menu_row` every other menu entry uses.
    fn playlist_menu_row(
        &mut self,
        theme: &Theme,
        playlist: &Playlist,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let cover = self.playlist_cover(theme, playlist, theme.small_cover_size, None, cx);
        let action = MenuAction::AddToPlaylist(playlist.id.clone());
        div()
            .id(SharedString::from(format!(
                "menu-row-add-to-{}",
                playlist.id
            )))
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap_small)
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
            // `flex_shrink_0` keeps the cover at its real size — without it, a long
            // playlist name's unconstrained text starves the fixed-size cover down to
            // nothing in the same flex row (confirmed empirically: a long name made the
            // cover disappear entirely). The name truncates instead of overflowing the
            // menu's fixed width, same as the sidebar's own long-name fix.
            .child(div().flex_shrink_0().child(cover))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .truncate()
                    .child(SharedString::from(playlist.name.clone())),
            )
            .into_any_element()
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
