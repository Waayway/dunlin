//! Catalog-side logic that is not HTTP and not UI: today the sort model every track
//! list shares. Shared by design (see the master plan's architecture target): nothing in
//! here may depend on gpui, so the mobile shells can sort the same way the desktop does.

mod sort;
mod sort_direction;
mod sort_field;
mod sortable;
mod track_list_id;
mod track_list_kind;
mod track_sort;

pub use sort::{sort_in_place, sorted};
pub use sort_direction::SortDirection;
pub use sort_field::SortField;
pub use sortable::Sortable;
pub use track_list_id::TrackListId;
pub use track_list_kind::TrackListKind;
pub use track_sort::TrackSort;
