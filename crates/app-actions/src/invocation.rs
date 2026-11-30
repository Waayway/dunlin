use crate::action_arg::ActionArg;
use crate::action_id::ActionId;

/// One action with the argument it is to be carried out with: what a palette row, a menu
/// row or an FFI call hands to the shell.
///
/// Separate from [`crate::AppAction`] on purpose: the registry entry is the *offer* (one
/// per action, `&'static`), an invocation is the *order* (one per concrete choice, and
/// cheap to copy into a click handler).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Invocation {
    pub id: ActionId,
    pub arg: ActionArg,
}

impl Invocation {
    /// An action with no argument.
    pub fn new(id: ActionId) -> Self {
        Self {
            id,
            arg: ActionArg::None,
        }
    }

    pub fn with(id: ActionId, arg: ActionArg) -> Self {
        Self { id, arg }
    }
}

impl From<ActionId> for Invocation {
    fn from(id: ActionId) -> Self {
        Self::new(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_an_invocation_with_no_argument() {
        assert_eq!(
            Invocation::from(ActionId::PlayPause),
            Invocation {
                id: ActionId::PlayPause,
                arg: ActionArg::None
            }
        );
    }
}
