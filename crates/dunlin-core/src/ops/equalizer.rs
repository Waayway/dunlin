use app_core::{EqPoint, OutputKey, auto_preamp_db, log_spaced_hz, peak_boost_db, response_db};

use crate::Core;
use crate::dto::{EqEditTarget, EqualizerSettings, OutputInfo, OutputProfile};
use crate::error::FacadeError;

/// The equalizer: a default profile plus one per output, resolved the same way the
/// desktop settings page resolves them (`app_settings::Settings::active_equalizer`/
/// `target_equalizer`) so an Android screen built on this needs no resolution logic of
/// its own.
impl Core {
    /// The curve actually playing right now: the current output's own profile if it has
    /// one, else the default.
    pub fn effective_equalizer(&self) -> EqualizerSettings {
        let settings = self.settings.current();
        let current = self.services.player.state().current_output;
        settings
            .active_equalizer(current.map(|info| info.key).as_ref())
            .clone()
            .into()
    }

    /// `Settings::equalizer`, whatever is or is not currently overridden for the output
    /// in use.
    pub fn default_equalizer(&self) -> EqualizerSettings {
        self.settings.current().equalizer.into()
    }

    /// Every output that has split off its own profile — the "outputs with their own
    /// EQ" list, and (together with `Default`, always valid) the full set of editable
    /// targets.
    pub fn output_profiles(&self) -> Vec<OutputProfile> {
        self.settings
            .current()
            .output_equalizers
            .into_iter()
            .map(|(key, profile)| OutputProfile {
                key: key.as_str().to_string(),
                label: profile.label,
                kind: profile.kind.into(),
                settings: profile.settings.into(),
            })
            .collect()
    }

    /// What an editor open on `target` should show: `default_equalizer()` for
    /// `Default`, or that output's own profile — falling back to the default if it has
    /// none yet, same as a live output falls back.
    pub fn target_equalizer(&self, target: EqEditTarget) -> EqualizerSettings {
        let settings = self.settings.current();
        let target = app_core::EqEditTarget::from(target);
        settings
            .active_equalizer(target.output_key())
            .clone()
            .into()
    }

    /// Writes `settings` to whichever profile `target` names, pushes the resolved curve
    /// to the player and persists. A no-op write for an `Output` target with no profile
    /// yet (see `Settings::set_target_equalizer`) — a shell is expected to check
    /// `output_profiles()` before offering to edit one.
    pub async fn set_target_equalizer(
        &self,
        target: EqEditTarget,
        settings: EqualizerSettings,
    ) -> Result<(), FacadeError> {
        let target = app_core::EqEditTarget::from(target);
        self.settings
            .update(|current| current.set_target_equalizer(&target, settings.into()));
        self.push_equalizer_profiles();
        self.persist_settings()
    }

    /// "Use a separate EQ for \<output\>": creates that output's own profile, a copy of
    /// the default at the moment it is created. Does nothing if the output already has
    /// one, so re-asking cannot throw away edits already made to it.
    pub async fn create_output_profile(&self, output: OutputInfo) -> Result<(), FacadeError> {
        let output = app_core::OutputInfo::from(output);
        self.settings
            .update(|current| current.create_output_profile(&output));
        self.push_equalizer_profiles();
        self.persist_settings()
    }

    /// "Use the default EQ for \<output\>": removes that output's own profile outright.
    pub async fn remove_output_profile(&self, key: String) -> Result<(), FacadeError> {
        let key = OutputKey::new(key);
        self.settings
            .update(|current| current.remove_output_profile(&key));
        self.push_equalizer_profiles();
        self.persist_settings()
    }

    /// Tells the player which output is in use, for a host that knows better than the
    /// engine's own device-name resolution — Android's `AudioManager` route callback.
    /// Live state, not persisted: nothing to await and nothing to fail.
    pub fn set_active_output(&self, output: Option<OutputInfo>) {
        self.services.player.set_output_hint(output.map(Into::into));
    }

    /// The response curve `settings` draws, at `count` log-spaced frequencies across the
    /// audible range, at `sample_rate` — what a settings screen's graph plots. Mirrors
    /// `app_core::eq_response`, the exact function the desktop page's graph calls.
    pub fn eq_response_curve(
        &self,
        settings: EqualizerSettings,
        sample_rate: u32,
        count: u32,
    ) -> Vec<f64> {
        let settings = app_core::EqualizerSettings::from(settings);
        let points = settings.points();
        log_spaced_hz(
            EqPoint::MIN_FREQUENCY_HZ,
            EqPoint::MAX_FREQUENCY_HZ,
            count as usize,
        )
        .into_iter()
        .map(|hz| response_db(&points, settings.preamp_db, hz, sample_rate))
        .collect()
    }

    /// The points `settings` actually resolves to: its own `custom_points` behind
    /// `EqPreset::Custom`, or the named preset's ten ISO-centre peaks otherwise —
    /// `app_core::EqualizerSettings::points`, which is also what `eq_response_curve`
    /// above draws from.
    ///
    /// A shell that draws one draggable handle per point needs this and cannot derive
    /// it: `EqualizerSettings.custom_points` is the curve kept *behind* a named preset
    /// (so that Flat stays an A/B switch), not the curve on screen while that preset is
    /// chosen. The desktop page reads `points()` directly; phase 16 flattened the record
    /// for UniFFI without carrying the resolution across, which left the Android graph
    /// with no way to show a preset's own handles or to start a drag from one.
    pub fn eq_points(&self, settings: EqualizerSettings) -> Vec<crate::dto::EqPoint> {
        app_core::EqualizerSettings::from(settings)
            .points()
            .points
            .into_iter()
            .map(Into::into)
            .collect()
    }

    /// The bands' own loudest point, in dB — the clip-warning question, preamp-free.
    pub fn eq_peak_boost_db(&self, settings: EqualizerSettings) -> f64 {
        peak_boost_db(&app_core::EqualizerSettings::from(settings).points())
    }

    /// The one-click "auto preamp" answer for `settings`.
    pub fn eq_auto_preamp_db(&self, settings: EqualizerSettings) -> f32 {
        auto_preamp_db(&app_core::EqualizerSettings::from(settings).points())
    }

    /// Re-resolves the live equalizer for the current output and pushes it to the
    /// player — the one place every setter above goes through, so none of them has to
    /// remember to.
    fn push_equalizer_profiles(&self) {
        let settings = self.settings.current();
        let _ = self
            .services
            .player_settings
            .set_equalizer_profiles(settings.equalizer, settings.output_equalizers);
    }
}
