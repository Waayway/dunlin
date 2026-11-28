use gpui::{Pixels, Size, px};

/// The tallest a menu may render before it has to scroll instead of overflowing the
/// window — `viewport`'s height minus `margin` on both the top and the bottom.
///
/// Where the menu itself actually *opens* is gpui's own job
/// (`anchored().snap_to_window_with_margin`, in `context_menu.rs`): it measures the
/// panel's real, laid-out size and slides it back inside the window, which a
/// hand-estimated size cannot do reliably (an earlier version of this module tried —
/// `place_menu(anchor, size, viewport, margin) -> Point` — and its size estimate
/// undercounted a real menu's height, which still let the last row run off the bottom
/// edge despite the position math being correct; deleted rather than kept as a second,
/// unused mechanism). This function only decides the one thing `anchored()` does not:
/// the height cap a panel taller than the viewport needs *before* `anchored()` ever
/// measures it, so the capped height — not the natural one — is what gets positioned.
pub(crate) fn menu_max_height(viewport: Size<Pixels>, margin: Pixels) -> Pixels {
    (viewport.height - margin * 2.0).max(px(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARGIN: Pixels = px(8.0);

    #[test]
    fn menu_max_height_leaves_the_margin_on_both_top_and_bottom() {
        let viewport = Size {
            width: px(1280.0),
            height: px(800.0),
        };
        assert_eq!(menu_max_height(viewport, MARGIN), px(784.0));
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
