use gpui::{Anchor, Pixels, Point, Size, px};

/// The room a context menu is assumed to want below the cursor. A menu's real height is
/// the kit's to decide — `PopupMenu` measures itself during layout, long after the
/// anchor corner has to be chosen — so this is the tallest menu this app builds
/// (heading + separator + 8 rows, the playlist menu), measured off a screenshot at
/// 240px for the 7-row track menu and rounded up. It is only ever used to answer "is
/// there room below the cursor?", never to size or clip anything.
const MENU_HEIGHT_BUDGET: Pixels = px(280.0);

/// Which corner of the menu is pinned to the click: its top-left, so the menu drops
/// down from the cursor the way a menu normally does, or its bottom-left, so it opens
/// *upwards* when there is not enough room below — which is every right-click on the
/// player bar, sitting as it does on the window's bottom edge.
///
/// This is needed because the fit mode `render_context_menu` uses,
/// `anchored().snap_to_window_with_margin(..)`, does not switch anchors by itself:
/// `Anchored::prepaint` runs its anchor-switching branch for
/// `AnchoredFitMode::SwitchAnchor` only, and the margin variant purely slides an
/// overflowing menu back inside the window. Sliding does keep the menu on screen, but
/// it drags it over the cursor and over the very thing that was right-clicked (checked
/// by screenshot: a right-click on the player bar covered the player bar). Picking the
/// anchor up front is what actually opens the menu above the cursor; the snapping still
/// runs afterwards and is still the backstop for a menu too tall for either side.
pub(crate) fn menu_corner(position: Point<Pixels>, viewport: Size<Pixels>) -> Anchor {
    if viewport.height - position.y < MENU_HEIGHT_BUDGET {
        Anchor::BottomLeft
    } else {
        Anchor::TopLeft
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, size};

    use super::*;

    fn window() -> Size<Pixels> {
        size(px(1280.0), px(800.0))
    }

    #[test]
    fn a_click_with_room_below_opens_downwards() {
        assert_eq!(
            menu_corner(point(px(500.0), px(120.0)), window()),
            Anchor::TopLeft
        );
    }

    #[test]
    fn a_click_on_the_player_bar_opens_upwards() {
        // The bottom-left corner of the window: the bar's now-playing block, 20px up
        // from the bottom edge — the case this whole module exists for.
        assert_eq!(
            menu_corner(point(px(40.0), px(780.0)), window()),
            Anchor::BottomLeft
        );
    }

    #[test]
    fn the_switch_happens_exactly_where_the_room_runs_out() {
        let height = window().height;
        let just_enough = point(px(40.0), height - MENU_HEIGHT_BUDGET);
        let one_short = point(px(40.0), height - MENU_HEIGHT_BUDGET + px(1.0));
        assert_eq!(menu_corner(just_enough, window()), Anchor::TopLeft);
        assert_eq!(menu_corner(one_short, window()), Anchor::BottomLeft);
    }

    #[test]
    fn a_short_window_still_picks_a_corner_rather_than_giving_up() {
        // Shorter than the budget everywhere: every click opens upwards, and the
        // snapping in `anchored()` is what then keeps the menu inside the window.
        let tiny = size(px(400.0), px(200.0));
        assert_eq!(
            menu_corner(point(px(10.0), px(10.0)), tiny),
            Anchor::BottomLeft
        );
        assert_eq!(
            menu_corner(point(px(10.0), px(190.0)), tiny),
            Anchor::BottomLeft
        );
    }
}
