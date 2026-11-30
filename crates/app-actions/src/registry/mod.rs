//! The registry: every user action in the app, as four `const` lists.
//!
//! One list per group rather than one long one, so each file stays readable and a new
//! action is added next to the ones it belongs with. The lookups below are the only way
//! the rest of the app reaches them.

mod navigate;
mod playback;
mod settings;
mod view;

#[cfg(test)]
mod tests;

use crate::action::AppAction;
use crate::action_id::ActionId;
use crate::shortcut::Shortcut;

/// The groups in the order menus list them.
const GROUPS: [&[AppAction]; 4] = [
    playback::ACTIONS,
    navigate::ACTIONS,
    view::ACTIONS,
    settings::ACTIONS,
];

/// Every action, in registry order.
pub fn all() -> impl Iterator<Item = &'static AppAction> {
    GROUPS.into_iter().flat_map(|group| group.iter())
}

/// One action by id. `None` is unreachable for a registry that passes its own tests, and
/// is returned rather than panicked so a caller holding an id from a settings file (or
/// from an FFI call) cannot bring the app down with it.
pub fn find(id: ActionId) -> Option<&'static AppAction> {
    all().find(|action| action.id == id)
}

/// The action a key combination runs. Exact: `Alt+←` and `←` are different shortcuts and
/// find different actions, which is what keeps "go back" and "seek back" apart.
pub fn for_shortcut(shortcut: Shortcut) -> Option<&'static AppAction> {
    all().find(|action| action.shortcut == Some(shortcut))
}

/// Every action that has a shortcut, for a "keyboard shortcuts" list.
pub fn shortcuts() -> impl Iterator<Item = (&'static AppAction, Shortcut)> {
    all().filter_map(|action| action.shortcut.map(|shortcut| (action, shortcut)))
}
