use app_core::TrackDuration;
use integrations::mpris::MprisCommand;

/// A command the OS asked for, in terms common to `MPRemoteCommandCenter` (macOS) and
/// `SystemMediaTransportControls` (Windows, not implemented yet — see
/// `docs/macos-build.md`); whichever backend is active translates its own event type
/// into this one.
///
/// Every variant is only ever constructed by a platform backend (`macos::translate`
/// today), so a plain Linux build — which has none compiled in, since Linux keeps MPRIS
/// — never constructs one at all. Kept `allow(dead_code)` there rather than `cfg`-ed
/// away, the same reasoning `integrations::starters::Deps` already uses for its
/// MPRIS-only fields: the type exists on every platform so a future backend (Windows'
/// SMTC) has somewhere to put its events without widening this enum's shape first.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OsMediaEvent {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    Stop,
    /// A relative jump, in seconds (negative is backward). No backend emits this today
    /// (the macOS adapter never enables `skipForwardCommand`/`skipBackwardCommand`);
    /// kept so a future one that does has somewhere to put it.
    Seek(i64),
    /// An absolute scrub position, from Control Center's progress bar
    /// (`MPChangePlaybackPositionCommand`) or an SMTC timeline request.
    SetPosition(TrackDuration),
}

const MICROS_PER_SEC: i64 = 1_000_000;

/// Plans what an `OsMediaEvent` should do to the player by reusing exactly the decision
/// table the in-app buttons and the Linux MPRIS handler already use
/// (`integrations::mpris::plan`) rather than inventing a second one.
///
/// `current_track_path` is `None` when nothing is loaded, which makes `SetPosition` a
/// no-op: there is no track for an absolute position to belong to. (`plan` would reject a
/// mismatched path anyway; this just avoids needing a track at all to build the command.)
pub(crate) fn to_mpris_command(
    event: OsMediaEvent,
    current_track_path: Option<String>,
) -> Option<MprisCommand> {
    Some(match event {
        OsMediaEvent::Play => MprisCommand::Play,
        OsMediaEvent::Pause => MprisCommand::Pause,
        OsMediaEvent::Toggle => MprisCommand::PlayPause,
        OsMediaEvent::Next => MprisCommand::Next,
        OsMediaEvent::Previous => MprisCommand::Previous,
        OsMediaEvent::Stop => MprisCommand::Stop,
        OsMediaEvent::Seek(seconds) => MprisCommand::SeekBy(seconds.saturating_mul(MICROS_PER_SEC)),
        OsMediaEvent::SetPosition(position) => MprisCommand::SetPosition {
            track_path: current_track_path?,
            micros: i64::try_from(position.as_secs())
                .unwrap_or(i64::MAX / MICROS_PER_SEC)
                .saturating_mul(MICROS_PER_SEC),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATH: &str = "/org/mpris/MediaPlayer2/dunlin/track/1";

    #[test]
    fn transport_commands_map_one_to_one() {
        assert_eq!(
            to_mpris_command(OsMediaEvent::Play, None),
            Some(MprisCommand::Play)
        );
        assert_eq!(
            to_mpris_command(OsMediaEvent::Pause, None),
            Some(MprisCommand::Pause)
        );
        assert_eq!(
            to_mpris_command(OsMediaEvent::Toggle, None),
            Some(MprisCommand::PlayPause)
        );
        assert_eq!(
            to_mpris_command(OsMediaEvent::Next, None),
            Some(MprisCommand::Next)
        );
        assert_eq!(
            to_mpris_command(OsMediaEvent::Previous, None),
            Some(MprisCommand::Previous)
        );
        assert_eq!(
            to_mpris_command(OsMediaEvent::Stop, None),
            Some(MprisCommand::Stop)
        );
    }

    #[test]
    fn a_relative_seek_becomes_microseconds() {
        assert_eq!(
            to_mpris_command(OsMediaEvent::Seek(-5), None),
            Some(MprisCommand::SeekBy(-5_000_000))
        );
    }

    #[test]
    fn an_absolute_position_needs_a_current_track() {
        assert_eq!(
            to_mpris_command(
                OsMediaEvent::SetPosition(TrackDuration::from_secs(30)),
                None
            ),
            None
        );
        assert_eq!(
            to_mpris_command(
                OsMediaEvent::SetPosition(TrackDuration::from_secs(30)),
                Some(PATH.to_string())
            ),
            Some(MprisCommand::SetPosition {
                track_path: PATH.to_string(),
                micros: 30_000_000,
            })
        );
    }
}
