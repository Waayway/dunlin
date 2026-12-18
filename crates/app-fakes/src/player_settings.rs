use std::collections::BTreeMap;
use std::sync::Mutex;

use app_core::{
    AudioCacheSettings, AudioDevices, BufferAhead, CoreError, CrossfadeSecs, EqualizerSettings,
    LoudnessTarget, OutputEq, OutputKey, OutputRatePolicy, PlayerSettings, QualityPreference,
    ReplayGainMode,
};

/// What a `FakePlayerSettings` has been told, so a test can assert that moving a control
/// in the settings page really reached the player rather than only the config file.
#[derive(Debug, Clone, PartialEq)]
pub struct AppliedSettings {
    pub quality: QualityPreference,
    pub device: Option<String>,
    pub rate_policy: OutputRatePolicy,
    pub replay_gain: (ReplayGainMode, f32),
    pub crossfade: CrossfadeSecs,
    /// Whether leveling is on, and the target it aims at — kept even while it is off, so
    /// a test can see that moving the target reached the player.
    pub loudness_leveling: (bool, LoudnessTarget),
    /// The default equalizer, as last passed to `set_equalizer_profiles` — so a test can
    /// see that clicking a preset reached the player and not only the settings file.
    pub equalizer: EqualizerSettings,
    /// The per-output profiles, as last passed to `set_equalizer_profiles`.
    pub output_equalizers: BTreeMap<OutputKey, OutputEq>,
    pub buffer_ahead: BufferAhead,
    pub audio_cache: AudioCacheSettings,
}

impl Default for AppliedSettings {
    fn default() -> Self {
        Self {
            quality: QualityPreference::default(),
            device: None,
            rate_policy: OutputRatePolicy::default(),
            replay_gain: (ReplayGainMode::default(), 0.0),
            crossfade: CrossfadeSecs::OFF,
            loudness_leveling: (false, LoudnessTarget::DEFAULT),
            equalizer: EqualizerSettings::flat(),
            output_equalizers: BTreeMap::new(),
            buffer_ahead: BufferAhead::default(),
            audio_cache: AudioCacheSettings::default(),
        }
    }
}

/// A `PlayerSettings` that only remembers what it was asked to do. `--fake` mode and
/// tests: there is no engine behind it, so "applying" a setting is recording it.
#[derive(Default)]
pub struct FakePlayerSettings {
    applied: Mutex<AppliedSettings>,
}

impl FakePlayerSettings {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn applied(&self) -> AppliedSettings {
        self.lock().clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, AppliedSettings> {
        match self.applied.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

impl PlayerSettings for FakePlayerSettings {
    fn set_quality_preference(&self, preference: QualityPreference) {
        self.lock().quality = preference;
    }

    fn set_output_device(&self, device: Option<String>) -> Result<(), CoreError> {
        self.lock().device = device;
        Ok(())
    }

    fn set_output_rate_policy(&self, policy: OutputRatePolicy) -> Result<(), CoreError> {
        self.lock().rate_policy = policy;
        Ok(())
    }

    fn set_replay_gain(&self, mode: ReplayGainMode, pre_amp_db: f32) -> Result<(), CoreError> {
        self.lock().replay_gain = (mode, pre_amp_db);
        Ok(())
    }

    fn set_loudness_leveling(
        &self,
        enabled: bool,
        target: LoudnessTarget,
    ) -> Result<(), CoreError> {
        self.lock().loudness_leveling = (enabled, target);
        Ok(())
    }

    fn set_equalizer_profiles(
        &self,
        default: EqualizerSettings,
        output_equalizers: BTreeMap<OutputKey, OutputEq>,
    ) -> Result<(), CoreError> {
        let mut applied = self.lock();
        applied.equalizer = default;
        applied.output_equalizers = output_equalizers;
        Ok(())
    }

    fn set_crossfade(&self, crossfade: CrossfadeSecs) -> Result<(), CoreError> {
        self.lock().crossfade = crossfade;
        Ok(())
    }

    fn set_buffer_ahead(&self, ahead: BufferAhead) {
        self.lock().buffer_ahead = ahead;
    }

    fn set_audio_cache(&self, settings: AudioCacheSettings) {
        self.lock().audio_cache = settings;
    }
}

/// A fixed device list, so the settings page's dropdown has something to show in `--fake`
/// mode and in screenshots on a machine with no sound card at all.
pub struct FakeDevices {
    names: Vec<String>,
}

impl Default for FakeDevices {
    fn default() -> Self {
        Self {
            names: vec![
                "Built-in Audio Analog Stereo".to_string(),
                "Topping E30 (USB DAC)".to_string(),
                "HDMI / DisplayPort".to_string(),
            ],
        }
    }
}

impl FakeDevices {
    pub fn new() -> Self {
        Self::default()
    }

    /// An empty list, for the "no sound card at all" case.
    pub fn none() -> Self {
        Self { names: Vec::new() }
    }
}

impl AudioDevices for FakeDevices {
    fn output_devices(&self) -> Vec<String> {
        self.names.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setter_is_recorded() {
        let settings = FakePlayerSettings::new();
        assert_eq!(settings.applied(), AppliedSettings::default());

        settings.set_quality_preference(QualityPreference::Low);
        settings
            .set_output_device(Some("Topping E30 (USB DAC)".to_string()))
            .unwrap();
        settings
            .set_output_rate_policy(OutputRatePolicy::Fixed(48_000))
            .unwrap();
        settings
            .set_replay_gain(ReplayGainMode::Album, -3.0)
            .unwrap();
        settings.set_crossfade(CrossfadeSecs::new(6)).unwrap();
        settings
            .set_loudness_leveling(true, LoudnessTarget::new(-18))
            .unwrap();
        let equalizer = EqualizerSettings::flat().with_preset(app_core::EqPreset::Rock);
        settings
            .set_equalizer_profiles(equalizer.clone(), BTreeMap::new())
            .unwrap();
        settings.set_buffer_ahead(BufferAhead::Standard);
        let audio_cache = AudioCacheSettings {
            enabled: true,
            limit: app_core::AudioCacheLimit::TenGb,
        };
        settings.set_audio_cache(audio_cache);

        assert_eq!(
            settings.applied(),
            AppliedSettings {
                quality: QualityPreference::Low,
                device: Some("Topping E30 (USB DAC)".to_string()),
                rate_policy: OutputRatePolicy::Fixed(48_000),
                replay_gain: (ReplayGainMode::Album, -3.0),
                crossfade: CrossfadeSecs::new(6),
                loudness_leveling: (true, LoudnessTarget::new(-18)),
                equalizer,
                output_equalizers: BTreeMap::new(),
                buffer_ahead: BufferAhead::Standard,
                audio_cache,
            }
        );
    }

    #[test]
    fn the_fake_device_list_is_fixed_and_can_be_empty() {
        assert_eq!(FakeDevices::new().output_devices().len(), 3);
        assert!(FakeDevices::none().output_devices().is_empty());
    }
}
