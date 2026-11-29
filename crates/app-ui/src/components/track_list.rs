use std::rc::Rc;

use gpui::component::scroll::Scrollbar;
use gpui::component::{VirtualListScrollHandle, v_virtual_list};
use gpui::{
    AnyElement, Context, IntoElement, Pixels, SharedString, Size, Styled, Window, div, prelude::*,
    px, size,
};

use crate::app::AppShell;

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
pub(crate) fn virtual_list(
    id: SharedString,
    item_heights: Vec<Size<Pixels>>,
    gap: Pixels,
    window: &mut Window,
    cx: &mut Context<AppShell>,
    build_item: impl Fn(&mut AppShell, usize, &mut Window, &mut Context<AppShell>) -> AnyElement
    + 'static,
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
                    .map(|index| build_item(this, index, window, cx))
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
}
