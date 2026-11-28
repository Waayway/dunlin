use gpui::{Pixels, Point, Size, point, px};

/// Where a box of `size` should go so that, opened at `anchor` (its top-left corner, as
/// if the window had no edges at all), it stays fully inside `viewport` with at least
/// `margin` of room on the side it still has to give: shifted left when it would run
/// past the right edge, flipped upward when it would run past the bottom edge — and
/// clamped to `margin` on the near side when `size` itself is bigger than `viewport`
/// allows, since there is nowhere left to put it that would do better.
pub(crate) fn place_menu(
    anchor: Point<Pixels>,
    size: Size<Pixels>,
    viewport: Size<Pixels>,
    margin: Pixels,
) -> Point<Pixels> {
    point(
        place_axis(anchor.x, size.width, viewport.width, margin),
        place_axis(anchor.y, size.height, viewport.height, margin),
    )
}

/// One axis of [`place_menu`]: `anchor` is where the box would go with no window at all.
fn place_axis(anchor: Pixels, extent: Pixels, viewport_extent: Pixels, margin: Pixels) -> Pixels {
    let farthest_that_still_fits = viewport_extent - margin - extent;
    anchor.min(farthest_that_still_fits).max(margin)
}

/// The tallest a menu may render before it has to scroll instead of overflowing the
/// window — `viewport`'s height minus `margin` on both the top and the bottom.
pub(crate) fn menu_max_height(viewport: Size<Pixels>, margin: Pixels) -> Pixels {
    (viewport.height - margin * 2.0).max(px(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEWPORT: Size<Pixels> = Size {
        width: px(1280.0),
        height: px(800.0),
    };
    const MARGIN: Pixels = px(8.0);
    const MENU: Size<Pixels> = Size {
        width: px(240.0),
        height: px(300.0),
    };

    #[test]
    fn a_menu_that_already_fits_opens_exactly_at_the_cursor() {
        let anchor = point(px(100.0), px(100.0));
        assert_eq!(place_menu(anchor, MENU, VIEWPORT, MARGIN), anchor);
    }

    #[test]
    fn shifts_left_when_it_would_run_past_the_right_edge() {
        // Right-most element: a click near the right edge of the window.
        let anchor = point(px(1200.0), px(100.0));
        let placed = place_menu(anchor, MENU, VIEWPORT, MARGIN);
        assert_eq!(placed.x, px(1280.0) - MARGIN - MENU.width);
        assert_eq!(placed.y, anchor.y, "only the horizontal axis should move");
    }

    #[test]
    fn flips_upward_when_it_would_run_past_the_bottom_edge() {
        // Last visible row: a click near the bottom edge of the window.
        let anchor = point(px(100.0), px(760.0));
        let placed = place_menu(anchor, MENU, VIEWPORT, MARGIN);
        assert_eq!(placed.y, px(800.0) - MARGIN - MENU.height);
        assert_eq!(placed.x, anchor.x, "only the vertical axis should move");
    }

    #[test]
    fn shifts_both_axes_at_the_bottom_right_corner() {
        let anchor = point(px(1200.0), px(760.0));
        let placed = place_menu(anchor, MENU, VIEWPORT, MARGIN);
        assert_eq!(placed.x, px(1280.0) - MARGIN - MENU.width);
        assert_eq!(placed.y, px(800.0) - MARGIN - MENU.height);
    }

    #[test]
    fn the_margin_is_kept_on_every_side_after_placement() {
        for anchor in [
            point(px(0.0), px(0.0)),
            point(px(1200.0), px(760.0)),
            point(px(-50.0), px(900.0)),
        ] {
            let placed = place_menu(anchor, MENU, VIEWPORT, MARGIN);
            assert!(placed.x >= MARGIN, "{anchor:?} -> {placed:?}");
            assert!(placed.y >= MARGIN, "{anchor:?} -> {placed:?}");
            assert!(
                placed.x + MENU.width <= VIEWPORT.width - MARGIN,
                "{anchor:?} -> {placed:?}"
            );
            assert!(
                placed.y + MENU.height <= VIEWPORT.height - MARGIN,
                "{anchor:?} -> {placed:?}"
            );
        }
    }

    #[test]
    fn an_anchor_before_the_margin_is_clamped_up_to_it() {
        let anchor = point(px(-20.0), px(-20.0));
        assert_eq!(
            place_menu(anchor, MENU, VIEWPORT, MARGIN),
            point(MARGIN, MARGIN)
        );
    }

    #[test]
    fn a_menu_taller_than_the_viewport_still_respects_the_near_margin() {
        let huge = Size {
            width: px(240.0),
            height: px(2000.0),
        };
        let placed = place_menu(point(px(100.0), px(400.0)), huge, VIEWPORT, MARGIN);
        assert_eq!(
            placed.y, MARGIN,
            "nowhere fits, so the top edge keeps the margin instead of going negative"
        );
    }

    #[test]
    fn menu_max_height_leaves_the_margin_on_both_top_and_bottom() {
        assert_eq!(menu_max_height(VIEWPORT, MARGIN), px(784.0));
    }

    #[test]
    fn menu_max_height_never_goes_negative_on_a_tiny_viewport() {
        let tiny = Size {
            width: px(100.0),
            height: px(4.0),
        };
        assert_eq!(menu_max_height(tiny, MARGIN), px(0.0));
    }
}
