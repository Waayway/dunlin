use app_core::{
    BufferAhead, CrossfadeSecs, LoudnessTarget, OutputRatePolicy, PRE_AMP_MAX_DB, PRE_AMP_MIN_DB,
    QualityPreference, ReplayGainMode,
};
use gpui::{AnyElement, Context, IntoElement, SharedString};

use crate::app::AppShell;
use crate::theme::Theme;

use super::controls::{radio_group, radio_row};
use super::{section, setting_row, toggle_row};

/// How far one click of the pre-amp's -/+ moves it.
const PRE_AMP_STEP_DB: f32 = 0.5;

/// The label the device dropdown shows for `output_device: None`.
const SYSTEM_DEFAULT: &str = "System default";

impl AppShell {
    pub(crate) fn settings_playback(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let settings = self.settings.current();

        let mut quality = Vec::new();
        for preference in QualityPreference::ALL {
            quality.push(radio_row(
                theme,
                format!("quality-{preference:?}"),
                preference.label(),
                settings.quality == preference,
                cx.listener(move |shell, _event, _window, cx| {
                    shell.edit_settings(|settings| settings.quality = preference, cx);
                }),
            ));
        }

        let mut gain_modes = Vec::new();
        for mode in ReplayGainMode::ALL {
            gain_modes.push(radio_row(
                theme,
                format!("replay-gain-{mode:?}"),
                mode.label(),
                settings.replay_gain == mode,
                cx.listener(move |shell, _event, _window, cx| {
                    shell.edit_settings(|settings| settings.replay_gain = mode, cx);
                }),
            ));
        }

        let mut rates = vec![radio_row(
            theme,
            "rate-native",
            OutputRatePolicy::Native.label(),
            settings.output_rate_policy == OutputRatePolicy::Native,
            cx.listener(|shell, _event, _window, cx| {
                shell.edit_settings(
                    |settings| settings.output_rate_policy = OutputRatePolicy::Native,
                    cx,
                );
            }),
        )];
        for rate in OutputRatePolicy::FIXED_CHOICES {
            let policy = OutputRatePolicy::Fixed(rate);
            rates.push(radio_row(
                theme,
                format!("rate-{rate}"),
                policy.label(),
                settings.output_rate_policy == policy,
                cx.listener(move |shell, _event, _window, cx| {
                    shell.edit_settings(|settings| settings.output_rate_policy = policy, cx);
                }),
            ));
        }

        let rows = vec![
            setting_row(
                theme,
                "Streaming quality",
                Some("Applies from the next track; what is playing keeps the quality it was resolved at.".into()),
                radio_group(theme, quality),
            ),
            setting_row(
                theme,
                "Output device",
                Some("Switching reopens the device, so expect a short gap.".into()),
                self.device_choices(theme, settings.output_device.as_deref(), cx),
            ),
            setting_row(
                theme,
                "Output sample rate",
                Some("Following the track is bit-exact; a fixed rate resamples instead of reopening the device at a rate change.".into()),
                radio_group(theme, rates),
            ),
            setting_row(
                theme,
                "Volume normalisation (ReplayGain)",
                Some("Per track evens out a shuffled queue; per album keeps an album's own loudness relationships.".into()),
                radio_group(theme, gain_modes),
            ),
            self.pre_amp_row(theme, &settings, cx),
            self.loudness_leveling_row(theme, settings.loudness_leveling, cx),
            self.loudness_target_row(theme, &settings, cx),
            self.crossfade_row(theme, settings.crossfade_secs, cx),
            self.buffer_ahead_row(theme, settings.buffer_ahead, cx),
            self.autoplay_row(theme, settings.autoplay, cx),
            self.keep_awake_row(theme, settings.keep_awake, cx),
        ];
        section(theme, "Playback", rows)
    }

    /// The read-ahead setting (D17/phase 22a): `Standard` is today's in-memory
    /// read-ahead, `Long` additionally spools the current and next track to disk ahead
    /// of time so a weak connection does not interrupt playback.
    fn buffer_ahead_row(
        &mut self,
        theme: &Theme,
        buffer_ahead: BufferAhead,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut choices = Vec::new();
        for ahead in BufferAhead::ALL {
            choices.push(radio_row(
                theme,
                format!("buffer-ahead-{ahead:?}"),
                ahead.label(),
                buffer_ahead == ahead,
                cx.listener(move |shell, _event, _window, cx| {
                    shell.edit_settings(|settings| settings.buffer_ahead = ahead, cx);
                }),
            ));
        }
        setting_row(
            theme,
            "Read-ahead",
            Some(
                "Fetch the current and next track ahead of time, so a weak connection does \
                 not interrupt playback. Uses mobile data for the next track even if you \
                 skip it."
                    .into(),
            ),
            radio_group(theme, choices),
        )
    }

    /// The crossfade length: the same −/value/+ triple as the pre-amp, in whole seconds,
    /// reading "Off" at zero (where every boundary stays gapless).
    fn crossfade_row(
        &mut self,
        theme: &Theme,
        crossfade: CrossfadeSecs,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let controls = vec![
            radio_row(
                theme,
                "crossfade-down",
                "−",
                false,
                cx.listener(move |shell, _event, _window, cx| {
                    shell.edit_settings(
                        |settings| settings.crossfade_secs = crossfade.stepped(-1),
                        cx,
                    );
                }),
            ),
            radio_row(
                theme,
                "crossfade-value",
                crossfade.label(),
                false,
                |_, _, _| {},
            ),
            radio_row(
                theme,
                "crossfade-up",
                "+",
                false,
                cx.listener(move |shell, _event, _window, cx| {
                    shell.edit_settings(
                        |settings| settings.crossfade_secs = crossfade.stepped(1),
                        cx,
                    );
                }),
            ),
        ];
        setting_row(
            theme,
            "Crossfade",
            Some(if crossfade.is_off() {
                "Off: one track follows the next with no gap and no overlap.".into()
            } else {
                format!(
                    "The next track fades up over the last {} of this one, up to {} s. \
                     Takes effect at the next track.",
                    crossfade.label(),
                    CrossfadeSecs::MAX_SECS
                )
                .into()
            }),
            radio_group(theme, controls),
        )
    }

    /// Loudness leveling: the toggle that turns measuring on. Sits straight after the
    /// ReplayGain rows because that is the order the two are consulted in — a tag first,
    /// a measurement only when there is no tag.
    fn loudness_leveling_row(
        &mut self,
        theme: &Theme,
        leveling: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        setting_row(
            theme,
            "Level tracks without a ReplayGain tag",
            Some(
                "Measures each such track (EBU R128) the first time it plays through and \
                 evens it out from the next play on. Tagged tracks are left to their tag."
                    .into(),
            ),
            toggle_row(
                theme,
                "loudness-leveling",
                leveling,
                cx.listener(move |shell, _event, _window, cx| {
                    shell.edit_settings(|settings| settings.loudness_leveling = !leveling, cx);
                }),
            ),
        )
    }

    /// The leveling target: the same −/value/+ triple as the pre-amp and the crossfade,
    /// in whole LUFS, inert-looking while leveling is off.
    fn loudness_target_row(
        &mut self,
        theme: &Theme,
        settings: &app_settings::Settings,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let target = settings.loudness_target;
        let off = !settings.loudness_leveling;
        let controls = vec![
            radio_row(
                theme,
                "loudness-target-down",
                "−",
                false,
                cx.listener(move |shell, _event, _window, cx| {
                    shell.edit_settings(
                        |settings| settings.loudness_target = target.stepped(-1),
                        cx,
                    );
                }),
            ),
            radio_row(
                theme,
                "loudness-target-value",
                target.label(),
                false,
                |_, _, _| {},
            ),
            radio_row(
                theme,
                "loudness-target-up",
                "+",
                false,
                cx.listener(move |shell, _event, _window, cx| {
                    shell
                        .edit_settings(|settings| settings.loudness_target = target.stepped(1), cx);
                }),
            ),
        ];
        setting_row(
            theme,
            "Loudness target",
            Some(if off {
                "Available once leveling is on.".into()
            } else {
                format!(
                    "Levelled tracks aim at {}, between {} and {} LUFS. A track with no \
                     headroom left is turned up only as far as it fits.",
                    target.label(),
                    LoudnessTarget::MIN_LUFS,
                    LoudnessTarget::MAX_LUFS
                )
                .into()
            }),
            radio_group(theme, controls),
        )
    }

    /// Autoplay (phase 25/D18): when the queue ends, keep playing recommendations
    /// seeded from it instead of stopping. On by default.
    fn autoplay_row(
        &mut self,
        theme: &Theme,
        autoplay: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        setting_row(
            theme,
            "Autoplay",
            Some("When your queue ends, keep playing similar music.".into()),
            toggle_row(
                theme,
                "autoplay",
                autoplay,
                cx.listener(move |shell, _event, _window, cx| {
                    shell.edit_settings(|settings| settings.autoplay = !autoplay, cx);
                }),
            ),
        )
    }

    /// The keep-awake toggle. Lives in Playback rather than in a section of its own:
    /// it only ever does anything while something is playing.
    fn keep_awake_row(
        &mut self,
        theme: &Theme,
        keep_awake: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        setting_row(
            theme,
            "Keep the screen awake while playing",
            Some(
                "Asks the desktop not to blank the screen or idle-suspend during playback; \
                 released as soon as you pause."
                    .into(),
            ),
            toggle_row(
                theme,
                "keep-awake",
                keep_awake,
                cx.listener(move |shell, _event, _window, cx| {
                    shell.edit_settings(|settings| settings.keep_awake = !keep_awake, cx);
                }),
            ),
        )
    }

    /// The device dropdown, filled from `AudioDevices` — a core trait, so this page never
    /// names a `cpal` type and a machine with no sound card simply shows the one
    /// "System default" entry.
    fn device_choices(
        &mut self,
        theme: &Theme,
        current: Option<&str>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut choices = vec![radio_row(
            theme,
            "device-default",
            SYSTEM_DEFAULT,
            current.is_none(),
            cx.listener(|shell, _event, _window, cx| {
                shell.edit_settings(|settings| settings.output_device = None, cx);
            }),
        )];
        for (index, name) in self
            .services
            .devices
            .output_devices()
            .into_iter()
            .enumerate()
        {
            let selected = current == Some(name.as_str());
            let chosen = name.clone();
            choices.push(radio_row(
                theme,
                format!("device-{index}"),
                SharedString::from(name),
                selected,
                cx.listener(move |shell, _event, _window, cx| {
                    let chosen = chosen.clone();
                    shell.edit_settings(|settings| settings.output_device = Some(chosen), cx);
                }),
            ));
        }
        radio_group(theme, choices)
    }

    /// The pre-amp: a -/+ pair plus the value, disabled-looking and inert while
    /// ReplayGain is off (where a pre-amp has nothing to apply to).
    fn pre_amp_row(
        &mut self,
        theme: &Theme,
        settings: &app_settings::Settings,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let off = settings.replay_gain == ReplayGainMode::Off;
        let value = settings.replay_gain_pre_amp_db;
        let controls = vec![
            radio_row(
                theme,
                "pre-amp-down",
                "−",
                false,
                cx.listener(move |shell, _event, _window, cx| {
                    shell.edit_settings(
                        |settings| {
                            settings.replay_gain_pre_amp_db =
                                (value - PRE_AMP_STEP_DB).max(PRE_AMP_MIN_DB);
                        },
                        cx,
                    );
                }),
            ),
            radio_row(
                theme,
                "pre-amp-value",
                format!("{value:+.1} dB"),
                false,
                |_, _, _| {},
            ),
            radio_row(
                theme,
                "pre-amp-up",
                "+",
                false,
                cx.listener(move |shell, _event, _window, cx| {
                    shell.edit_settings(
                        |settings| {
                            settings.replay_gain_pre_amp_db =
                                (value + PRE_AMP_STEP_DB).min(PRE_AMP_MAX_DB);
                        },
                        cx,
                    );
                }),
            ),
        ];
        setting_row(
            theme,
            "Pre-amp",
            Some(if off {
                "Available once normalisation is on.".into()
            } else {
                format!("Applied on top of the tag, between {PRE_AMP_MIN_DB:+.0} and {PRE_AMP_MAX_DB:+.0} dB.")
                    .into()
            }),
            radio_group(theme, controls),
        )
    }
}
