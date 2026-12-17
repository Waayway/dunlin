use std::collections::BTreeMap;

use crate::{
    BufferAhead, CoreError, CrossfadeSecs, EqualizerSettings, LoudnessTarget, OutputEq, OutputKey,
    OutputRatePolicy, QualityPreference, ReplayGainMode,
};

/// The settings a running player applies live, split out of [`crate::Player`] so the
/// settings page can hold just this (and so a view that only changes settings cannot
/// accidentally start playback).
///
/// Every method is synchronous: an implementation only hands a value to the playback
/// engine's command channel or stores it for the next stream resolve, so there is
/// nothing to await and no reason to make the settings page spawn a task per keystroke.
pub trait PlayerSettings: Send + Sync {
    /// Applies from the next stream resolve on — the track already playing keeps the
    /// quality it was resolved at, which is what makes this safe to change mid-track.
    fn set_quality_preference(&self, preference: QualityPreference);

    /// `None` means the system default device. Reopens the output device, so it is
    /// audible immediately (a short gap at the switch).
    fn set_output_device(&self, device: Option<String>) -> Result<(), CoreError>;

    /// Takes effect at the next track, since the policy decides how the sink is opened.
    fn set_output_rate_policy(&self, policy: OutputRatePolicy) -> Result<(), CoreError>;

    /// `pre_amp_db` is ignored when `mode` is [`ReplayGainMode::Off`]. Applies to the
    /// next track; the gain of the one already decoding is fixed when it was loaded.
    fn set_replay_gain(&self, mode: ReplayGainMode, pre_amp_db: f32) -> Result<(), CoreError>;

    /// Loudness leveling: pull tracks the catalog has no ReplayGain tag for towards
    /// `target`, measuring each of them the first time it plays through. Tags stay first
    /// choice, so a tagged track is unaffected either way. Applies to the next track;
    /// the one already decoding keeps the scale it was loaded with, same as
    /// [`PlayerSettings::set_replay_gain`].
    fn set_loudness_leveling(&self, enabled: bool, target: LoudnessTarget)
    -> Result<(), CoreError>;

    /// The default equalizer plus every output's own profile. The player resolves which
    /// one actually applies from whichever output is current (`PlayerState.current_output`,
    /// set by the engine's own `EngineEvent::OutputChanged` or a host's
    /// `Player::set_output_hint`) and sends only that one curve to the engine — see
    /// `app_settings::Settings::active_equalizer`, which this mirrors so a caller never
    /// has to resolve it itself. Called again, with the same resolution, whenever the
    /// current output changes, so switching to a USB DAC with its own profile retunes
    /// the live signal without a settings-page click.
    ///
    /// Unlike the three setters above this applies *immediately*, mid-track: the
    /// equalizer is a stage on the output rather than a per-track multiplier fixed when
    /// the track was loaded, which is what makes the settings page audible while you drag
    /// a band. A flat curve bypasses the stage entirely.
    fn set_equalizer_profiles(
        &self,
        default: EqualizerSettings,
        output_equalizers: BTreeMap<OutputKey, OutputEq>,
    ) -> Result<(), CoreError>;

    /// How long the next track overlaps the one playing.
    /// [`CrossfadeSecs::OFF`] keeps every boundary gapless. Applies from the next track
    /// boundary on — an overlap already running plays out as it started.
    fn set_crossfade(&self, crossfade: CrossfadeSecs) -> Result<(), CoreError>;

    /// How far ahead of the speaker the current and next track are kept fetched
    /// (D17/phase 22a). Applies from the next resolve on: a track already spooling, or
    /// already not spooling, finishes exactly as it started. Infallible — it only picks
    /// which source factory the *next* `Load`/`QueueNext` uses, nothing the engine's
    /// command channel needs to see.
    fn set_buffer_ahead(&self, ahead: BufferAhead);
}

/// The output devices the machine offers, as display names. A trait so the settings page
/// stays pure: the real implementation asks `cpal` (through `playback`), the fake
/// returns a fixed list, and neither makes the UI depend on an audio backend.
pub trait AudioDevices: Send + Sync {
    /// Device display names, without the "system default" entry — the UI adds that
    /// itself, because it maps to `None` rather than to a name.
    fn output_devices(&self) -> Vec<String>;
}
