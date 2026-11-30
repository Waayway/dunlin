use crate::action_id::ActionId;
use crate::registry;
use crate::reserved::ReservedChord;

/// Why a chord cannot simply be bound to an action.
///
/// Two cases, and they are not the same offer: another action's chord can be taken from
/// it if the user says so, while a chord the app itself owns cannot be had at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conflict {
    /// Another action already runs this chord. Replaceable: the keyboard page offers it,
    /// and [`crate::Keymap::rebind_replacing`] carries it out.
    Action(ActionId),
    /// The shell or every text box in the app owns this chord. Not replaceable.
    Reserved(&'static ReservedChord),
}

impl Conflict {
    /// Whether the user can be offered a "Replace" button for this.
    pub fn is_replaceable(self) -> bool {
        matches!(self, Self::Action(_))
    }

    /// The sentence the keyboard page shows. Names the other action rather than its id,
    /// because "Play or pause already uses it" is what the user needs to decide.
    pub fn message(self) -> String {
        match self {
            Self::Action(id) => {
                let label = registry::find(id).map(|action| action.label).unwrap_or("");
                format!("{label} already uses this shortcut.")
            }
            Self::Reserved(held) => held.reason.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use app_keys::Shortcut;

    use super::*;
    use crate::reserved;

    #[test]
    fn an_action_conflict_names_the_action_and_can_be_replaced() {
        let conflict = Conflict::Action(ActionId::PlayPause);
        assert!(conflict.is_replaceable());
        assert_eq!(
            conflict.message(),
            "Play or pause already uses this shortcut."
        );
    }

    #[test]
    fn a_reserved_conflict_explains_itself_and_cannot_be_replaced() {
        let held = reserved::find(Shortcut::plain("escape")).expect("escape is reserved");
        let conflict = Conflict::Reserved(held);
        assert!(!conflict.is_replaceable());
        assert!(
            conflict.message().starts_with("Escape closes"),
            "{}",
            conflict.message()
        );
    }
}
