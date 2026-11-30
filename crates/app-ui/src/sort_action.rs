use app_catalog::{Sortable, TrackListId, TrackListKind, TrackSort, sorted};
use gpui::{
    Context, IntoElement, MouseButton, MouseDownEvent, SharedString, Styled, div, prelude::*,
};

use crate::app::AppShell;
use crate::menu_state::MenuTarget;
use crate::theme::Theme;

impl AppShell {
    /// What `list` is currently sorted by. Read straight from the settings hub, the same
    /// place every other persisted preference is read from, so a sort survives a restart
    /// without the pages holding a second copy of it.
    pub(crate) fn track_sort(&self, list: &TrackListId) -> TrackSort {
        self.settings.current().track_sorts.get(list)
    }

    /// The rows of `list`, in the order it was last left in. Generic over
    /// [`app_catalog::Sortable`], so the history page's `RecordedPlay` rows go through
    /// exactly the same call as the `Track` rows everywhere else.
    pub(crate) fn sorted_rows<T: Sortable>(&self, list: &TrackListId, rows: Vec<T>) -> Vec<T> {
        sorted(rows, self.track_sort(list))
    }

    /// Remembers `sort` for `list`. Goes through `edit_settings`, so it broadcasts and
    /// is written with the same debounce as every other setting — no second persistence
    /// path for sorting.
    pub(crate) fn set_track_sort(
        &mut self,
        list: TrackListId,
        sort: TrackSort,
        cx: &mut Context<Self>,
    ) {
        self.edit_settings(|settings| settings.track_sorts.set(&list, sort), cx);
    }

    /// The control above a track list that opens its sort menu, labelled with what the
    /// list is sorted by right now ("Playlist order", "Title ↑", "Date added ↓"), so the
    /// current order is readable without opening anything.
    ///
    /// The menu itself is the context menu this app already has
    /// (`components/context_menu.rs`): same popup, same anchoring, same click-outside
    /// backdrop, with [`MenuTarget::TrackSort`] as its target.
    pub(crate) fn sort_button(
        &mut self,
        theme: &Theme,
        kind: TrackListKind,
        list: TrackListId,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let current = self.track_sort(&list);
        let label = sort_button_label(kind, current);
        let element_id = SharedString::from(format!("sort-{list}"));
        let target = MenuTarget::TrackSort {
            list,
            kind,
            current,
        };
        let active = !current.is_none();

        div()
            .id(element_id)
            .flex_none()
            .px(theme.gap)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .bg(theme.surface_active)
            .text_color(if active { theme.text } else { theme.text_muted })
            .hover(|row| row.bg(theme.surface_hover))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_menu(target.clone(), event.position, window, cx);
                }),
            )
            .child(label)
    }
}

/// "Playlist order" while the list is in its own order, "Title ↑" once it is sorted —
/// the field and the direction, because a sort nobody can see the direction of reads as
/// a bug.
fn sort_button_label(kind: TrackListKind, sort: TrackSort) -> SharedString {
    match sort.field {
        None => SharedString::from(kind.own_order_label()),
        Some(field) => SharedString::from(format!(
            "{} {}",
            kind.field_label(field),
            sort.direction.arrow()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_catalog::{SortDirection, SortField};

    #[test]
    fn an_unsorted_list_is_labelled_with_its_own_order() {
        assert_eq!(
            sort_button_label(TrackListKind::Playlist, TrackSort::NONE),
            SharedString::from("Playlist order")
        );
        assert_eq!(
            sort_button_label(TrackListKind::History, TrackSort::NONE),
            SharedString::from("Most recent first")
        );
    }

    #[test]
    fn a_sorted_list_is_labelled_with_the_field_and_an_arrow() {
        assert_eq!(
            sort_button_label(TrackListKind::Favorites, TrackSort::by(SortField::Title)),
            SharedString::from("Title ↑")
        );
        assert_eq!(
            sort_button_label(
                TrackListKind::Favorites,
                TrackSort {
                    field: Some(SortField::DateAdded),
                    direction: SortDirection::Descending,
                }
            ),
            SharedString::from("Date added ↓")
        );
    }

    #[test]
    fn the_history_page_calls_its_date_what_it_is() {
        assert_eq!(
            sort_button_label(TrackListKind::History, TrackSort::by(SortField::DateAdded)),
            SharedString::from("Date played ↓")
        );
    }
}
