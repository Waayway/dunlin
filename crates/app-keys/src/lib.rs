//! Key chords: one combination of modifiers and a key, and the one place they are
//! parsed and formatted.
//!
//! Nothing here knows about actions, windows, or a UI toolkit — it is the vocabulary
//! `app-settings` writes to the file, `app-actions` hangs its registry's defaults on and
//! `app-ui` turns a keystroke into. Keeping it a crate of its own is what lets the
//! settings file store a chord without depending on the action registry (which depends on
//! the settings in turn).
//!
//! - [`KeyName`] — the key itself, named the way gpui names keys (`"f"`, `"space"`,
//!   `"left"`, `"f11"`, `","`), inline and `Copy` so a [`Shortcut`] can sit in a `const`
//!   list *and* be recorded at runtime.
//! - [`Modifiers`] — Ctrl-or-Cmd (`primary`), Alt, Shift.
//! - [`Shortcut`] — the chord: modifiers plus a key, with the human hint
//!   ([`Shortcut::label`]) and the typing guard ([`Shortcut::blocked_by_typing`]).
//! - [`chord`] — `parse` and `format`: the only text form, and the one a settings file
//!   holds.

mod key_name;
mod modifiers;
mod shortcut;

pub mod chord;

pub use chord::ChordError;
pub use key_name::KeyName;
pub use modifiers::{Modifiers, PrimaryName};
pub use shortcut::Shortcut;
