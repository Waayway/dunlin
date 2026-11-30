//! Every action a user can ask Dunlin for, in one registry.
//!
//! One list, one id per action, no UI toolkit anywhere in the crate: the desktop shell
//! feeds it to the keyboard, to the command palette and (phase 7k) to the shortcut
//! editor, and the Android and iOS shells of phase 9/10 will feed the same list to their
//! menus. That is why nothing here mentions gpui, a window, or a pixel — an action is its
//! id, its label, what it takes as an argument, and when it is available.
//!
//! The pieces:
//!
//! - [`ActionId`] — the stable name of an action, the one thing that may be persisted.
//! - [`Shortcut`] — a key chord, from [`app_keys`]; [`Keymap`] is the registry's defaults
//!   with the user's own rebindings over the top, and the one thing that answers "what
//!   runs this key" and "what key runs this".
//! - [`AppAction`] — the registry entry: id, label, group, search keywords, the kind of
//!   argument it takes and the predicate that says when it can run.
//! - [`ActionContext`] — the facts the predicates (and the argument lists) read: what is
//!   playing, which page is in front of the user, what the settings currently say.
//! - [`Invocation`] — an id plus a concrete [`ActionArg`]: what a shell carries out.
//! - [`entries`] — the registry expanded into one row per runnable invocation, which is
//!   what a palette or a menu lists.
//! - [`fuzzy`] — the pure matcher and ranking those rows are filtered with.

mod action;
mod action_arg;
mod action_group;
mod action_id;
mod conflict;
mod context;
mod entry;
pub mod fuzzy;
mod invocation;
mod keymap;
mod registry;
pub mod reserved;

pub use action::AppAction;
pub use action_arg::{ActionArg, ArgumentChoice, ArgumentKind};
pub use action_group::ActionGroup;
pub use action_id::ActionId;
pub use conflict::Conflict;
pub use context::ActionContext;
pub use entry::{ActionEntry, entries};
pub use fuzzy::{Candidate, Ranked, fuzzy_score, rank};
pub use invocation::Invocation;
pub use keymap::Keymap;
pub use registry::{all, find, for_shortcut, shortcuts};
pub use reserved::{RESERVED, ReservedChord};
// Re-exported so a shell needs one import for "an action and the keys that run it". The
// chord vocabulary itself lives in `app-keys`, below the settings file (which stores the
// user's own chords) and so below this crate.
pub use app_keys::{KeyName, Modifiers, PrimaryName, Shortcut, chord};
