use crate::action::{AppAction, always, needs_track};
use crate::action_arg::ArgumentKind::{self, None as NoArg};
use crate::action_group::ActionGroup::Playback;
use crate::action_id::ActionId;
use crate::shortcut::Shortcut;

/// Everything the transport, the queue's order and the audio path can be asked for.
///
/// The shortcuts are the ones `app-ui` handled by hand before this registry existed
/// (phases 1b-7h), written down unchanged: the key handler now resolves through here.
pub(super) const ACTIONS: &[AppAction] = &[
    AppAction {
        id: ActionId::PlayPause,
        label: "Play or pause",
        group: Playback,
        keywords: &["resume", "stop", "toggle"],
        argument: NoArg,
        shortcut: Some(Shortcut::plain("space")),
        enabled: needs_track,
    },
    AppAction {
        id: ActionId::Next,
        label: "Next track",
        group: Playback,
        keywords: &["skip", "forward"],
        argument: NoArg,
        shortcut: Some(Shortcut::plain("n")),
        enabled: needs_track,
    },
    AppAction {
        id: ActionId::Previous,
        label: "Previous track",
        group: Playback,
        keywords: &["back", "last"],
        argument: NoArg,
        shortcut: Some(Shortcut::plain("p")),
        enabled: needs_track,
    },
    AppAction {
        id: ActionId::SeekForward,
        label: "Seek forward 5 seconds",
        group: Playback,
        keywords: &["scrub", "jump"],
        argument: NoArg,
        shortcut: Some(Shortcut::plain("right")),
        enabled: needs_track,
    },
    AppAction {
        id: ActionId::SeekBackward,
        label: "Seek back 5 seconds",
        group: Playback,
        keywords: &["scrub", "jump", "rewind"],
        argument: NoArg,
        shortcut: Some(Shortcut::plain("left")),
        enabled: needs_track,
    },
    // The volume keys live on the focused slider itself (Up/Down there, which is not a
    // window-wide binding), so they have no shortcut of their own here — and they work
    // with nothing loaded, like the slider does.
    AppAction {
        id: ActionId::VolumeUp,
        label: "Volume up",
        group: Playback,
        keywords: &["louder"],
        argument: NoArg,
        shortcut: None,
        enabled: always,
    },
    AppAction {
        id: ActionId::VolumeDown,
        label: "Volume down",
        group: Playback,
        keywords: &["quieter", "softer"],
        argument: NoArg,
        shortcut: None,
        enabled: always,
    },
    AppAction {
        id: ActionId::ToggleMute,
        label: "Mute or unmute",
        group: Playback,
        keywords: &["silence", "volume"],
        argument: NoArg,
        shortcut: None,
        enabled: always,
    },
    AppAction {
        id: ActionId::SetShuffle,
        label: "Shuffle",
        group: Playback,
        keywords: &["random", "mix", "album runs", "artist runs"],
        argument: ArgumentKind::Shuffle,
        shortcut: None,
        enabled: always,
    },
    AppAction {
        id: ActionId::CycleShuffle,
        label: "Cycle the shuffle mode",
        group: Playback,
        keywords: &["random", "next mode"],
        argument: NoArg,
        shortcut: None,
        enabled: always,
    },
    AppAction {
        id: ActionId::Reshuffle,
        label: "Reshuffle the queue",
        group: Playback,
        keywords: &["again", "random", "reorder"],
        argument: NoArg,
        shortcut: None,
        // Reordering what is still to come needs more than one track still to come.
        enabled: |context| context.queue_len > 1,
    },
    AppAction {
        id: ActionId::SetRepeat,
        label: "Repeat",
        group: Playback,
        keywords: &["loop"],
        argument: ArgumentKind::Repeat,
        shortcut: None,
        enabled: always,
    },
    AppAction {
        id: ActionId::CycleRepeat,
        label: "Cycle the repeat mode",
        group: Playback,
        keywords: &["loop", "next mode"],
        argument: NoArg,
        shortcut: None,
        enabled: always,
    },
    AppAction {
        id: ActionId::SetSpeed,
        label: "Playback speed",
        group: Playback,
        keywords: &["faster", "slower", "rate", "tempo"],
        argument: ArgumentKind::Speed,
        shortcut: None,
        enabled: needs_track,
    },
    AppAction {
        id: ActionId::SetSleepTimer,
        label: "Sleep timer",
        group: Playback,
        keywords: &["bedtime", "fade out", "stop after"],
        argument: ArgumentKind::Sleep,
        shortcut: None,
        enabled: always,
    },
    AppAction {
        id: ActionId::SetCrossfade,
        label: "Crossfade",
        group: Playback,
        keywords: &["overlap", "fade", "gapless"],
        argument: ArgumentKind::Crossfade,
        shortcut: None,
        enabled: always,
    },
    AppAction {
        id: ActionId::StartRadio,
        label: "Start radio from the queue",
        group: Playback,
        keywords: &["station", "mix", "similar"],
        argument: NoArg,
        shortcut: None,
        // The station is seeded from the whole queue, so an empty one seeds nothing.
        enabled: |context| context.queue_len > 0 || context.has_track,
    },
];
