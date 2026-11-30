/// The stable name of one action.
///
/// An enum, so every shell that dispatches actions is forced by the compiler to handle
/// all of them, and a string id on the side, because that is what may leave the process:
/// a persisted shortcut binding (phase 7k), an FFI call from Kotlin or Swift (phase 8c),
/// a control-API request (phase 11a). The string is part of the file format from the
/// moment it is written down — rename a variant freely, never its [`ActionId::as_str`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ActionId {
    // Transport
    PlayPause,
    Next,
    Previous,
    SeekForward,
    SeekBackward,
    VolumeUp,
    VolumeDown,
    ToggleMute,
    SetShuffle,
    CycleShuffle,
    Reshuffle,
    SetRepeat,
    CycleRepeat,
    SetSpeed,
    SetSleepTimer,
    SetCrossfade,
    StartRadio,

    // Navigation
    GoHome,
    GoSearch,
    GoCollection,
    GoQueue,
    GoLyrics,
    GoHistory,
    GoActivity,
    GoSettings,
    NavBack,
    NavForward,

    // The window itself
    ToggleNowPlaying,
    ToggleFullscreen,
    OpenCommandPalette,

    // Library and settings
    SortTrackList,
    ToggleAiTracks,
    SetEqualizerPreset,
    SetTheme,
}

impl ActionId {
    /// Every id, in the order the registry lists them. The registry is checked against
    /// this (`registry::tests`), so an action added here without an entry fails the
    /// build's tests rather than going quietly missing from every menu.
    pub const ALL: [Self; 34] = [
        Self::PlayPause,
        Self::Next,
        Self::Previous,
        Self::SeekForward,
        Self::SeekBackward,
        Self::VolumeUp,
        Self::VolumeDown,
        Self::ToggleMute,
        Self::SetShuffle,
        Self::CycleShuffle,
        Self::Reshuffle,
        Self::SetRepeat,
        Self::CycleRepeat,
        Self::SetSpeed,
        Self::SetSleepTimer,
        Self::SetCrossfade,
        Self::StartRadio,
        Self::GoHome,
        Self::GoSearch,
        Self::GoCollection,
        Self::GoQueue,
        Self::GoLyrics,
        Self::GoHistory,
        Self::GoActivity,
        Self::GoSettings,
        Self::NavBack,
        Self::NavForward,
        Self::ToggleNowPlaying,
        Self::ToggleFullscreen,
        Self::OpenCommandPalette,
        Self::SortTrackList,
        Self::ToggleAiTracks,
        Self::SetEqualizerPreset,
        Self::SetTheme,
    ];

    /// The id as it is written down outside the process. Namespaced by area, so a
    /// settings file or an FFI log reads as a sentence.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PlayPause => "playback.play_pause",
            Self::Next => "playback.next",
            Self::Previous => "playback.previous",
            Self::SeekForward => "playback.seek_forward",
            Self::SeekBackward => "playback.seek_backward",
            Self::VolumeUp => "playback.volume_up",
            Self::VolumeDown => "playback.volume_down",
            Self::ToggleMute => "playback.mute",
            Self::SetShuffle => "playback.shuffle",
            Self::CycleShuffle => "playback.shuffle_cycle",
            Self::Reshuffle => "playback.reshuffle",
            Self::SetRepeat => "playback.repeat",
            Self::CycleRepeat => "playback.repeat_cycle",
            Self::SetSpeed => "playback.speed",
            Self::SetSleepTimer => "playback.sleep_timer",
            Self::SetCrossfade => "playback.crossfade",
            Self::StartRadio => "playback.radio",
            Self::GoHome => "nav.home",
            Self::GoSearch => "nav.search",
            Self::GoCollection => "nav.collection",
            Self::GoQueue => "nav.queue",
            Self::GoLyrics => "nav.lyrics",
            Self::GoHistory => "nav.history",
            Self::GoActivity => "nav.activity",
            Self::GoSettings => "nav.settings",
            Self::NavBack => "nav.back",
            Self::NavForward => "nav.forward",
            Self::ToggleNowPlaying => "view.now_playing",
            Self::ToggleFullscreen => "view.fullscreen",
            Self::OpenCommandPalette => "view.command_palette",
            Self::SortTrackList => "library.sort",
            Self::ToggleAiTracks => "settings.ai_tracks",
            Self::SetEqualizerPreset => "settings.equalizer_preset",
            Self::SetTheme => "settings.theme",
        }
    }

    /// The id back from its string, for a stored binding or an FFI call. `None` for a
    /// name this build does not know, which a reader must treat as "ignore this entry"
    /// rather than as an error: a settings file written by a newer version may name an
    /// action that does not exist here yet.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|id| id.as_str() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_id_has_a_distinct_string_that_round_trips() {
        let mut seen = std::collections::BTreeSet::new();
        for id in ActionId::ALL {
            assert!(seen.insert(id.as_str()), "{id:?} repeats an id string");
            assert_eq!(ActionId::from_name(id.as_str()), Some(id));
        }
        assert_eq!(seen.len(), ActionId::ALL.len());
    }

    #[test]
    fn every_id_is_namespaced_by_area() {
        for id in ActionId::ALL {
            assert!(
                id.as_str().contains('.'),
                "{id:?} is not namespaced: {}",
                id.as_str()
            );
        }
    }

    #[test]
    fn an_unknown_name_is_not_an_error() {
        assert_eq!(ActionId::from_name("playback.teleport"), None);
        assert_eq!(ActionId::from_name(""), None);
    }
}
