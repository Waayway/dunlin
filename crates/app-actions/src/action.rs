use crate::action_arg::ArgumentKind;
use crate::action_group::ActionGroup;
use crate::action_id::ActionId;
use crate::context::ActionContext;
use crate::shortcut::Shortcut;

/// One entry of the registry: everything that is true of an action whatever shell is
/// showing it.
#[derive(Debug, Clone, Copy)]
pub struct AppAction {
    pub id: ActionId,
    /// What a menu row, a palette row or a shortcut list calls it. Imperative and
    /// without a trailing "…", because it is also the thing the fuzzy matcher searches.
    pub label: &'static str,
    pub group: ActionGroup,
    /// Extra words the search matches: the synonyms a user is as likely to type as the
    /// label ("skip" for Next, "dark" for the theme).
    pub keywords: &'static [&'static str],
    pub argument: ArgumentKind,
    /// The key combination that runs it out of the box, or `None` for an action that has
    /// no default binding. Phase 7k's editor replaces this with the user's own map; the
    /// palette and the keyboard both read whatever is current.
    pub shortcut: Option<Shortcut>,
    /// When the action can actually run. A plain function pointer, so the registry stays
    /// a `const` list and a predicate cannot capture a service by accident.
    pub enabled: fn(&ActionContext) -> bool,
}

impl AppAction {
    /// Whether the action can run right now. Signed-in is checked here rather than in
    /// 36 predicates: nothing in the app is reachable before the user has logged in.
    pub fn is_enabled(&self, context: &ActionContext) -> bool {
        context.logged_in && (self.enabled)(context)
    }
}

/// The predicate of an action that is always available to a signed-in user.
pub(crate) fn always(_context: &ActionContext) -> bool {
    true
}

/// …and one that needs something loaded in the player: every transport action, because
/// "Pause" with an empty queue is a row that does nothing.
pub(crate) fn needs_track(context: &ActionContext) -> bool {
    context.has_track
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(enabled: fn(&ActionContext) -> bool) -> AppAction {
        AppAction {
            id: ActionId::PlayPause,
            label: "Play or pause",
            group: ActionGroup::Playback,
            keywords: &[],
            argument: ArgumentKind::None,
            shortcut: None,
            enabled,
        }
    }

    #[test]
    fn nothing_is_enabled_before_the_user_is_signed_in() {
        let signed_out = ActionContext {
            logged_in: false,
            has_track: true,
            ..ActionContext::default()
        };
        assert!(!action(always).is_enabled(&signed_out));
        assert!(!action(needs_track).is_enabled(&signed_out));
    }

    #[test]
    fn a_transport_action_needs_something_in_the_player() {
        let idle = ActionContext::default();
        assert!(action(always).is_enabled(&idle));
        assert!(!action(needs_track).is_enabled(&idle));

        let playing = ActionContext {
            has_track: true,
            ..ActionContext::default()
        };
        assert!(action(needs_track).is_enabled(&playing));
    }
}
