use std::rc::Rc;

use gpui::component::scroll::Scrollbar;
use gpui::component::{VirtualListScrollHandle, v_virtual_list};
use gpui::{
    AnyElement, Context, IntoElement, Pixels, SharedString, Size, Styled, Window, div, prelude::*,
    px, size,
};

/// One row's height, repeated `row_count` times, with an optional fixed-height leading
/// item — a page header that should scroll away together with its rows, as a single
/// list, rather than sit in a second, nested scroll area (see `virtual_list`'s doc).
///
/// The virtual list needs every item's height up front; unlike the item it measures for
/// cross-axis width, it never measures one for its main-axis height. A `None` width here
/// is deliberate: every row and the header both render at the list's own width, so there
/// is nothing to measure per item on the axis that matters.
pub(crate) fn item_heights(
    row_count: usize,
    row_height: Pixels,
    header_height: Option<Pixels>,
) -> Vec<Size<Pixels>> {
    let mut sizes = Vec::with_capacity(row_count + header_height.is_some() as usize);
    sizes.extend(header_height.map(|height| size(px(0.0), height)));
    sizes.extend(std::iter::repeat_n(size(px(0.0), row_height), row_count));
    sizes
}

/// The row index behind `item_index`, or `None` when it is the header slot (always item
/// 0, when there is one).
pub(crate) fn row_for_item(item_index: usize, has_header: bool) -> Option<usize> {
    if has_header {
        item_index.checked_sub(1)
    } else {
        Some(item_index)
    }
}

/// Renders `item_heights.len()` items through `build_item` (called with each item's
/// index — item 0 is the header, if `item_heights` starts with one; see `row_for_item`),
/// building only the rows in or near the viewport instead of every row in the list on
/// every render — what phase 6g replaced a plain `.children(all_rows)` with on every
/// page long enough to matter (playlist/album tracks, search results, favorites,
/// history, the queue). Carries its own scrollbar, overlaid rather than reserving a
/// gutter, so it never shifts the fixed trailing columns a track row lines up across
/// pages.
///
/// A page with a header above its rows (the playlist/album cover block) puts the header
/// in as this same list's item 0 instead of a sibling above a nested scroll area: two
/// scroll areas stacked — an outer one for the header-and-list page, an inner one the
/// virtual list brings with it — would leave the inner one with no definite height to
/// size its viewport from, and would scroll the header separately from the rows instead
/// of the two moving together the way they always have.
///
/// `id` keys the scroll position so it survives this list's own re-renders (a fresh
/// `VirtualListScrollHandle` every render would reset to the top every frame — gpui's
/// scroll offset lives on the handle, not the element id); use a different `id` per
/// distinct list so two lists do not share one scroll position. `gap` is applied
/// uniformly between every pair of consecutive items, header included — a theme token,
/// never a literal, per this app's "no hard-coded sizes outside theme.rs" rule.
pub(crate) fn virtual_list<V: Render>(
    id: SharedString,
    item_heights: Vec<Size<Pixels>>,
    gap: Pixels,
    window: &mut Window,
    cx: &mut Context<V>,
    build_item: impl Fn(&mut V, usize, &mut Window, &mut Context<V>) -> AnyElement + 'static,
) -> AnyElement {
    let scroll_handle = window
        .use_keyed_state(format!("virtual-list-scroll-{id}"), cx, |_, _| {
            VirtualListScrollHandle::new()
        })
        .read(cx)
        .clone();
    let sizes = Rc::new(item_heights);
    let view = cx.entity();

    div()
        .relative()
        .size_full()
        .child(
            v_virtual_list(view, id.clone(), sizes, move |this, range, window, cx| {
                range
                    .map(|index| {
                        // Each item is laid out as its own root (`layout_as_root`), not as a
                        // flex child of a stretching parent like a plain `.children(rows)`
                        // column: a `.flex()` row has no implicit width there and shrinks to
                        // its content, throwing every row's trailing columns out of line with
                        // each other. Force full width here, once, for every list this builds.
                        div()
                            .w_full()
                            .child(build_item(this, index, window, cx))
                            .into_any_element()
                    })
                    .collect::<Vec<_>>()
            })
            .track_scroll(&scroll_handle)
            .gap(gap)
            .size_full(),
        )
        .child(
            div().absolute().inset_0().child(
                Scrollbar::vertical(&scroll_handle)
                    .id(format!("virtual-list-scrollbar-{id}"))
                    .viewport_from_layout(),
            ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    #[test]
    fn no_rows_and_no_header_is_an_empty_list() {
        assert_eq!(item_heights(0, px(48.0), None), Vec::new());
    }

    #[test]
    fn no_rows_with_a_header_is_just_the_header() {
        assert_eq!(
            item_heights(0, px(48.0), Some(px(160.0))),
            vec![size(px(0.0), px(160.0))]
        );
    }

    #[test]
    fn one_row_with_no_header() {
        assert_eq!(
            item_heights(1, px(48.0), None),
            vec![size(px(0.0), px(48.0))]
        );
    }

    #[test]
    fn one_row_with_a_header_puts_the_header_first() {
        assert_eq!(
            item_heights(1, px(48.0), Some(px(160.0))),
            vec![size(px(0.0), px(160.0)), size(px(0.0), px(48.0))]
        );
    }

    #[test]
    fn every_row_gets_the_same_height() {
        let sizes = item_heights(500, px(48.0), None);
        assert_eq!(sizes.len(), 500);
        assert!(sizes.iter().all(|s| s.height == px(48.0)));
    }

    #[test]
    fn row_for_item_has_no_header_to_skip_when_there_is_none() {
        assert_eq!(row_for_item(0, false), Some(0));
        assert_eq!(row_for_item(41, false), Some(41));
    }

    #[test]
    fn row_for_item_skips_the_header_slot() {
        assert_eq!(row_for_item(0, true), None);
        assert_eq!(row_for_item(1, true), Some(0));
        assert_eq!(row_for_item(41, true), Some(40));
    }

    /// Three items whose own content is a different width each — the same shape as a
    /// track row whose title/quality text differs row to row — inside a `virtual_list`
    /// narrower than every one of them. Guards the regression this list's item wrapper
    /// fixes: without forcing each item to the list's own width, a `.flex()` row sizes
    /// to its content when laid out as the virtual list's root, so rows with different
    /// content end up with different widths and their trailing columns stop lining up.
    struct VaryingWidthItems;

    impl Render for VaryingWidthItems {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(virtual_list(
                "varying-widths".into(),
                item_heights(3, px(20.0), None),
                px(0.0),
                window,
                cx,
                |_, index, _, _| {
                    let content_width = px(20.0 + index as f32 * 60.0);
                    div()
                        .flex()
                        .flex_row()
                        .child(div().w(content_width).h(px(20.0)))
                        .debug_selector(move || format!("varying-item-{index}"))
                        .into_any_element()
                },
            ))
        }
    }

    #[gpui::test]
    fn items_with_different_content_widths_share_one_right_edge(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| VaryingWidthItems);
        cx.update(|window, cx| window.draw(cx).clear(cx));

        let bounds_0 = cx
            .debug_bounds("varying-item-0")
            .expect("varying-item-0 did not paint");
        let bounds_1 = cx
            .debug_bounds("varying-item-1")
            .expect("varying-item-1 did not paint");
        let bounds_2 = cx
            .debug_bounds("varying-item-2")
            .expect("varying-item-2 did not paint");

        let right_edge_0 = bounds_0.origin.x + bounds_0.size.width;
        let right_edge_1 = bounds_1.origin.x + bounds_1.size.width;
        let right_edge_2 = bounds_2.origin.x + bounds_2.size.width;
        assert_eq!(right_edge_0, right_edge_1);
        assert_eq!(right_edge_1, right_edge_2);
    }
}
