use app_core::{OutputRatePolicy, QualityPreference, ReplayGainMode, clamp_pre_amp_db};
use integration_config::IntegrationsConfig;
use serde::{Deserialize, Serialize};

use crate::migrate::CURRENT_VERSION;
use crate::now_playing_tab::NowPlayingTab;
use crate::theme_choice::ThemeChoice;
use crate::track_sorts::TrackSorts;

/// How big the on-disk image cache may grow, in MB, when nothing says otherwise. Same
/// 500 MB `app-images` has always used; it lives here now so the settings page can move
/// it and `app-images` is told the value instead of hardcoding it.
pub const DEFAULT_IMAGE_CACHE_MB: u64 = 500;

/// The sizes the Storage slider snaps to.
pub const IMAGE_CACHE_MB_CHOICES: [u64; 5] = [100, 250, 500, 1_000, 2_000];

/// Everything the app persists that is not a secret and not a window geometry.
///
/// `#[serde(default)]` plus a plain `version` field is the whole compatibility story:
/// an older file is upgraded by `migrate`, a newer one still loads field by field, and
/// unknown fields are ignored rather than rejected (no `deny_unknown_fields` anywhere in
/// this document, including the nested `IntegrationsConfig`: this file is written by the
/// app itself, so a field a future version added must not make today's build refuse the
/// whole file — a nested rejection would throw away every other setting with it).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Bumped whenever a field's meaning changes in a way `serde(default)` cannot
    /// absorb. Written as the current version on every save.
    pub version: u32,

    // Playback
    pub quality: QualityPreference,
    /// `None` is the system default output device.
    pub output_device: Option<String>,
    pub output_rate_policy: OutputRatePolicy,
    pub replay_gain: ReplayGainMode,
    pub replay_gain_pre_amp_db: f32,
    /// The volume **slider position** (`0.0..=1.0`), not a gain and not a percentage:
    /// the slider is a dB curve (`app_core::volume`), and persisting the position is
    /// what keeps the saved setting meaningful if that curve is ever retuned. 0 is mute.
    pub volume: f32,

    // Appearance
    pub theme: ThemeChoice,

    // Storage
    pub image_cache_mb: u64,

    // Library
    /// Reload the queue the app was closed with, paused, at startup.
    pub restore_queue: bool,

    /// Which tab the Now Playing view's right-hand panel last showed.
    pub now_playing_tab: NowPlayingTab,

    /// How each track list was last sorted, keyed by list id. Per list, not global: see
    /// [`TrackSorts`].
    pub track_sorts: TrackSorts,

    /// Everything the desktop integrations read: an `enabled` flag per integration plus
    /// the advanced keys (a self-hosted ListenBrainz URL, the MPRIS bus name, the
    /// scrobble queue policy, the Discord timestamp mode). The toggles are what the
    /// settings page draws; the rest is file-only, which is why the whole
    /// `IntegrationsConfig` is persisted rather than four bools.
    ///
    /// No secret is in here and none may be added: the ListenBrainz token and the
    /// Last.fm session key go to the OS keyring through `integrations::SecretStore`.
    pub integrations: IntegrationsConfig,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: CURRENT_VERSION,
            quality: QualityPreference::default(),
            output_device: None,
            output_rate_policy: OutputRatePolicy::default(),
            replay_gain: ReplayGainMode::default(),
            replay_gain_pre_amp_db: 0.0,
            volume: app_core::volume::DEFAULT_POSITION,
            theme: ThemeChoice::default(),
            image_cache_mb: DEFAULT_IMAGE_CACHE_MB,
            restore_queue: true,
            now_playing_tab: NowPlayingTab::default(),
            track_sorts: TrackSorts::default(),
            integrations: IntegrationsConfig::default(),
        }
    }
}

impl Settings {
    /// Forces every field into a range the rest of the app can rely on, so a
    /// hand-edited (or truncated, or future-version) file cannot feed a NaN pre-amp
    /// into the gain path or a 0-byte cache budget into the image cache. Run on every
    /// load and on every change.
    pub fn sanitized(mut self) -> Self {
        self.replay_gain_pre_amp_db = clamp_pre_amp_db(self.replay_gain_pre_amp_db);
        // A NaN volume is the one field where "clamp to the safe end" is wrong: silence
        // on startup reads as "the app is broken". A hand-edited 400 % is still clamped
        // down to unity, though — nothing may amplify.
        self.volume = if self.volume.is_nan() {
            app_core::volume::DEFAULT_POSITION
        } else {
            app_core::volume::clamp_position(self.volume)
        };
        let smallest = IMAGE_CACHE_MB_CHOICES[0];
        let largest = IMAGE_CACHE_MB_CHOICES[IMAGE_CACHE_MB_CHOICES.len() - 1];
        self.image_cache_mb = self.image_cache_mb.clamp(smallest, largest);
        if let OutputRatePolicy::Fixed(rate) = self.output_rate_policy
            && rate == 0
        {
            self.output_rate_policy = OutputRatePolicy::Native;
        }
        // An empty device name would match no device at all, which looks like "the
        // setting is broken" rather than "use the default".
        if self.output_device.as_deref().map(str::trim) == Some("") {
            self.output_device = None;
        }
        self.integrations.sanitize();
        self.track_sorts.sanitize();
        self.version = CURRENT_VERSION;
        self
    }

    /// The cache budget in bytes, for `app-images`.
    pub fn image_cache_bytes(&self) -> u64 {
        self.image_cache_mb.saturating_mul(1024 * 1024)
    }

    /// The pre-amp the engine should apply: zero when ReplayGain is off, so "off"
    /// really means "no gain", not "the tag plus 0 dB".
    pub fn effective_pre_amp_db(&self) -> f32 {
        match self.replay_gain {
            ReplayGainMode::Off => 0.0,
            _ => clamp_pre_amp_db(self.replay_gain_pre_amp_db),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_what_the_brief_asks_for() {
        let settings = Settings::default();
        assert_eq!(settings.version, CURRENT_VERSION);
        assert_eq!(settings.quality, QualityPreference::Max);
        assert_eq!(settings.output_device, None);
        assert_eq!(settings.output_rate_policy, OutputRatePolicy::Native);
        assert_eq!(settings.image_cache_mb, DEFAULT_IMAGE_CACHE_MB);
        assert!(settings.restore_queue);
        assert_eq!(settings.theme, ThemeChoice::System);
        assert_eq!(settings.now_playing_tab, NowPlayingTab::Lyrics);
        assert!(
            settings.track_sorts.is_empty(),
            "every list starts in its own order"
        );
        // Position 0.7 on the dB curve: -18 dB, the fresh-install volume.
        assert_eq!(settings.volume, 0.7);
        assert_eq!(app_core::volume_label(settings.volume), "-18 dB");
    }

    #[test]
    fn an_out_of_range_or_broken_volume_is_made_safe() {
        let clamped = |volume| {
            Settings {
                volume,
                ..Settings::default()
            }
            .sanitized()
            .volume
        };
        assert_eq!(clamped(4.0), 1.0, "nothing may amplify above unity");
        assert_eq!(clamped(-1.0), 0.0);
        assert_eq!(
            clamped(f32::NAN),
            app_core::volume::DEFAULT_POSITION,
            "a broken file must not start the app silent"
        );
        assert_eq!(clamped(0.42), 0.42);
    }

    #[test]
    fn round_trips_through_json() {
        let settings = Settings {
            quality: QualityPreference::High,
            output_device: Some("Topping E30".to_string()),
            output_rate_policy: OutputRatePolicy::Fixed(96_000),
            replay_gain: ReplayGainMode::Album,
            replay_gain_pre_amp_db: -3.5,
            theme: ThemeChoice::Light,
            image_cache_mb: 1_000,
            restore_queue: false,
            now_playing_tab: NowPlayingTab::Queue,
            ..Settings::default()
        };
        let text = serde_json::to_string_pretty(&settings).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&text).unwrap(), settings);
    }

    /// A remembered sort has to survive a save and a reload, which is the whole point of
    /// keeping it here rather than in the shell.
    #[test]
    fn a_remembered_sort_round_trips_and_is_sanitized() {
        let list = app_catalog::TrackListKind::Playlist.list_id("abc");
        let mut settings = Settings::default();
        settings.track_sorts.set(
            &list,
            app_catalog::TrackSort::by(app_catalog::SortField::Duration),
        );
        let settings = settings.sanitized();

        let text = serde_json::to_string_pretty(&settings).unwrap();
        let reloaded: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(reloaded, settings);
        assert_eq!(
            reloaded.track_sorts.get(&list),
            app_catalog::TrackSort::by(app_catalog::SortField::Duration)
        );

        let broken: Settings = serde_json::from_str(r#"{"track_sorts": {"": {}}}"#).unwrap();
        assert!(
            broken.sanitized().track_sorts.is_empty(),
            "an entry no list can use is dropped on load"
        );
    }

    #[test]
    fn an_empty_object_is_the_default_settings() {
        assert_eq!(
            serde_json::from_str::<Settings>("{}").unwrap(),
            Settings::default()
        );
    }

    #[test]
    fn unknown_fields_are_tolerated() {
        let settings: Settings =
            serde_json::from_str(r#"{"quality": "low", "crossfade_secs": 7}"#).unwrap();
        assert_eq!(settings.quality, QualityPreference::Low);
    }

    #[test]
    fn sanitizing_clamps_every_out_of_range_field() {
        let settings = Settings {
            replay_gain_pre_amp_db: f32::NAN,
            image_cache_mb: 0,
            output_rate_policy: OutputRatePolicy::Fixed(0),
            output_device: Some("   ".to_string()),
            version: 0,
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(settings.replay_gain_pre_amp_db, 0.0);
        assert_eq!(settings.image_cache_mb, IMAGE_CACHE_MB_CHOICES[0]);
        assert_eq!(settings.output_rate_policy, OutputRatePolicy::Native);
        assert_eq!(settings.output_device, None);
        assert_eq!(settings.version, CURRENT_VERSION);

        let huge = Settings {
            image_cache_mb: u64::MAX,
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(huge.image_cache_mb, 2_000);
    }

    #[test]
    fn off_means_no_pre_amp_at_all() {
        let settings = Settings {
            replay_gain: ReplayGainMode::Off,
            replay_gain_pre_amp_db: 6.0,
            ..Settings::default()
        };
        assert_eq!(settings.effective_pre_amp_db(), 0.0);
        let on = Settings {
            replay_gain: ReplayGainMode::Track,
            ..settings
        };
        assert_eq!(on.effective_pre_amp_db(), 6.0);
    }

    #[test]
    fn the_cache_budget_is_reported_in_bytes() {
        let settings = Settings {
            image_cache_mb: 250,
            ..Settings::default()
        };
        assert_eq!(settings.image_cache_bytes(), 250 * 1024 * 1024);
    }
}
