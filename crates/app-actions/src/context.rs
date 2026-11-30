use app_catalog::{TrackListKind, TrackSort};
use app_core::{CrossfadeSecs, EqPreset, PlaybackSpeed, RepeatMode, ShuffleMode};
use app_settings::ThemeChoice;

use crate::keymap::Keymap;

/// A snapshot of everything the registry's predicates and argument lists read.
///
/// Built by the shell once per palette render (or once per keystroke) and handed in by
/// value: the registry never reaches into a service, which is what keeps it free of
/// `Arc<dyn …>`, of async, and of any platform at all. It is also what makes the
/// predicates testable with a literal.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionContext {
    /// Nothing is available before the user is signed in; checked once, in
    /// [`crate::AppAction::is_enabled`], rather than in every predicate.
    pub logged_in: bool,
    /// Whether anything is loaded in the player at all.
    pub has_track: bool,
    /// How many tracks are still to play, user queue included.
    pub queue_len: usize,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    /// What kind of track list the page in front of the user shows, if it shows one:
    /// what [`crate::ActionId::SortTrackList`] would sort, and which fields it offers.
    pub sort_list: Option<TrackListKind>,
    /// How that list is sorted right now, for the check mark on the chosen row.
    pub sort: TrackSort,
    pub shuffle: ShuffleMode,
    pub repeat: RepeatMode,
    pub speed: PlaybackSpeed,
    /// Whether a sleep timer is counting down, so "Off" is only offered when it does
    /// something.
    pub sleep_armed: bool,
    pub crossfade: CrossfadeSecs,
    pub equalizer_preset: EqPreset,
    pub theme: ThemeChoice,
    pub allow_ai_tracks: bool,
    /// Which key runs what, the user's own rebindings included. Here rather than read
    /// from the registry directly, so a palette row and the keyboard page cannot disagree
    /// about what a shortcut is: both read the context they were handed.
    pub keys: Keymap,
}

impl Default for ActionContext {
    fn default() -> Self {
        Self {
            logged_in: true,
            has_track: false,
            queue_len: 0,
            can_go_back: false,
            can_go_forward: false,
            sort_list: None,
            sort: TrackSort::NONE,
            shuffle: ShuffleMode::Off,
            repeat: RepeatMode::Off,
            speed: PlaybackSpeed::NORMAL,
            sleep_armed: false,
            crossfade: CrossfadeSecs::OFF,
            equalizer_preset: EqPreset::Flat,
            theme: ThemeChoice::System,
            allow_ai_tracks: false,
            keys: Keymap::defaults(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh context is "signed in, nothing playing": the state a logged-in app with
    /// an empty queue is in, so a test only has to write down what it cares about.
    #[test]
    fn the_default_context_is_signed_in_with_nothing_playing() {
        let context = ActionContext::default();
        assert!(context.logged_in);
        assert!(!context.has_track);
        assert_eq!(context.queue_len, 0);
        assert_eq!(context.sort_list, None);
    }
}
