use gpui::component::menu::PopupMenu;
use gpui::{
    AnyElement, Context, Entity, MouseButton, Pixels, Point, SharedString, Styled, Window,
    anchored, deferred, div, prelude::*, px,
};

use crate::app::AppShell;
use crate::components::menu_placement;

/// Kept clear between a popup and every window edge — the brief's 8px.
const MARGIN: Pixels = px(8.0);

/// Puts an open `PopupMenu` on top of the shell, above the page: positioned at the click
/// that opened it (which corner of the menu lands on the cursor is
/// `menu_placement::menu_corner`'s call, so a menu opened near the bottom edge — every
/// one the player bar opens — grows upwards instead of being slid back over the cursor),
/// with a transparent full-window backdrop that closes it on any outside click.
///
/// Shared by the track/album/playlist context menu (`components/context_menu.rs`) and
/// the player bar's sleep menu (`components/sleep_menu.rs`): the two differ only in what
/// they put in the menu and in what closing it means, which is `close`.
pub(crate) fn popup_layer(
    id: &'static str,
    width: Pixels,
    anchor: Point<Pixels>,
    popup: Entity<PopupMenu>,
    close: impl Fn(&mut AppShell, &mut Context<AppShell>) + Clone + 'static,
    window: &Window,
    cx: &mut Context<AppShell>,
) -> AnyElement {
    let corner = menu_placement::menu_corner(anchor, window.viewport_size());
    let close_on_right = close.clone();
    div()
        .id(SharedString::from(id))
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _event, _window, cx| close(this, cx)),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, _event, _window, cx| close_on_right(this, cx)),
        )
        .child(
            deferred(
                anchored()
                    .position(anchor)
                    .anchor(corner)
                    .snap_to_window_with_margin(MARGIN)
                    .child(div().w(width).child(popup)),
            )
            .with_priority(1),
        )
        .into_any_element()
}
