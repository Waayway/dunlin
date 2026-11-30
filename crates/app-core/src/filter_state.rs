use std::sync::Mutex;

use crate::CatalogFilter;

/// The live [`CatalogFilter`], shared between the settings page (which writes it) and
/// the filtering catalog (which reads it on every call).
///
/// A concrete type in `Services` rather than a trait: there is no I/O behind it, so a
/// fake would be a copy of these nine lines. Same poison handling as `SettingsHub`
/// (`into_inner`): a panic while a filter was being swapped must not take the catalog
/// down with it.
#[derive(Debug, Default)]
pub struct FilterState {
    current: Mutex<CatalogFilter>,
}

impl FilterState {
    pub fn new(filter: CatalogFilter) -> Self {
        Self {
            current: Mutex::new(filter),
        }
    }

    pub fn current(&self) -> CatalogFilter {
        match self.current.lock() {
            Ok(guard) => guard.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    pub fn set(&self, filter: CatalogFilter) {
        match self.current.lock() {
            Ok(mut guard) => *guard = filter,
            Err(poisoned) => *poisoned.into_inner() = filter,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ArtistId, BlockList};

    #[test]
    fn starts_as_pass_through_and_takes_what_is_set() {
        let state = FilterState::default();
        assert!(state.current().is_pass_through());
        state.set(CatalogFilter {
            blocked: BlockList::new([ArtistId::new("a1")], []),
            prefer_clean: true,
            ..CatalogFilter::default()
        });
        let current = state.current();
        assert!(current.prefer_clean);
        assert!(current.blocked.blocks_artist(&ArtistId::new("a1")));
    }
}
