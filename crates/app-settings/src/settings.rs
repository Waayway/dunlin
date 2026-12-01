use app_core::{
    BlockList, BlockedArtist, BlockedTrack, CatalogFilter, CrossfadeSecs, EqualizerSettings,
    LoudnessTarget, OutputRatePolicy, QualityPreference, ReplayGainMode, clamp_pre_amp_db,
};
use integration_config::IntegrationsConfig;
use serde::{Deserialize, Serialize};

use crate::migrate::CURRENT_VERSION;
use crate::now_playing_tab::NowPlayingTab;
use crate::shortcut_overrides::ShortcutOverrides;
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
    /// Measure tracks the catalog has no ReplayGain tag for and pull them towards
    /// [`Settings::loudness_target`]. Off out of the box: ReplayGain stays first choice
    /// and a fresh install levels exactly what it levelled before this existed, so
    /// nobody's library changes loudness because they upgraded.
    pub loudness_leveling: bool,
    /// Where leveling aims, in whole LUFS. Read even while `loudness_leveling` is off, so
    /// the choice survives switching the feature off and on again.
    pub loudness_target: LoudnessTarget,
    /// How long one track overlaps the next. `0` keeps every boundary gapless, which is
    /// what a fresh install does.
    pub crossfade_secs: CrossfadeSecs,
    /// The parametric equalizer: the chosen preset, the points drawn by hand, and the
    /// pre-amp. Flat out of the box, which the engine passes through bit for bit.
    ///
    /// Written here between the normalisation fields above and the volume below because
    /// that is the order the engine applies them in: ReplayGain/leveling, then the
    /// equalizer (with its automatic headroom), then the volume slider.
    pub equalizer: EqualizerSettings,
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

    /// Artists whose music is never shown or played. Names are stored next to the ids
    /// so the settings page can offer an "Unblock" row that says who it is.
    pub blocked_artists: Vec<BlockedArtist>,
    /// Individual tracks that are never shown or played.
    pub blocked_tracks: Vec<BlockedTrack>,
    /// Pick the clean edition of a track or album when TIDAL returns both.
    pub prefer_clean: bool,
    /// May TIDAL's AI-labelled tracks play? Off out of the box (D4 and the owner's
    /// answer of 2026-11-29): they are kept out of playback — radio stations today —
    /// while search still lists them with their AI badge, which is the point of the
    /// decision. Nothing can detect an *untagged* AI track.
    pub allow_ai_tracks: bool,
    /// Ask the desktop not to blank the screen or suspend while something is playing.
    pub keep_awake: bool,

    /// The keyboard shortcuts the user rebound, cleared or moved — and nothing else. See
    /// [`ShortcutOverrides`]: the default map is deliberately not in the file, so a
    /// change to a default still reaches an install whose owner never touched it.
    pub shortcuts: ShortcutOverrides,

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
            loudness_leveling: false,
            loudness_target: LoudnessTarget::DEFAULT,
            crossfade_secs: CrossfadeSecs::OFF,
            equalizer: EqualizerSettings::flat(),
            volume: app_core::volume::DEFAULT_POSITION,
            theme: ThemeChoice::default(),
            image_cache_mb: DEFAULT_IMAGE_CACHE_MB,
            restore_queue: true,
            now_playing_tab: NowPlayingTab::default(),
            track_sorts: TrackSorts::default(),
            blocked_artists: Vec::new(),
            blocked_tracks: Vec::new(),
            prefer_clean: false,
            allow_ai_tracks: false,
            keep_awake: true,
            shortcuts: ShortcutOverrides::default(),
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
        // Deserialising reads the bare number, so the type's own range is re-applied here
        // rather than only in `CrossfadeSecs::new`.
        self.crossfade_secs = self.crossfade_secs.clamped();
        // Same story: the file holds the bare number, so the type's range is re-applied
        // here as well as in `LoudnessTarget::new`.
        self.loudness_target = self.loudness_target.clamped();
        // And again: the file holds a bare point list, so a hand-edited +40 dB point is
        // pulled back into range here rather than only in `EqPoint::new`.
        self.equalizer = self.equalizer.clamped();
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
        self.shortcuts.sanitize();
        // One entry per id, first one wins: blocking the same artist from two different
        // pages must not grow the file (or the settings list) a line at a time.
        let mut seen_artists = std::collections::HashSet::new();
        self.blocked_artists
            .retain(|entry| !entry.id.as_str().is_empty() && seen_artists.insert(entry.id.clone()));
        let mut seen_tracks = std::collections::HashSet::new();
        self.blocked_tracks
            .retain(|entry| !entry.id.as_str().is_empty() && seen_tracks.insert(entry.id.clone()));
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

    /// What the catalog should hide, built from the persisted lists. Pushed into
    /// `Services::filter` by `apply_settings`, so this is the one translation between
    /// "what the file says" and "what the catalog does".
    pub fn catalog_filter(&self) -> CatalogFilter {
        CatalogFilter {
            blocked: BlockList::new(
                self.blocked_artists.iter().map(|entry| entry.id.clone()),
                self.blocked_tracks.iter().map(|entry| entry.id.clone()),
            ),
            prefer_clean: self.prefer_clean,
            allow_ai: self.allow_ai_tracks,
        }
    }

    /// Adds an artist to the block list; blocking one that is already blocked keeps the
    /// first entry (and so the first name) rather than adding a second.
    pub fn block_artist(&mut self, entry: BlockedArtist) {
        if !self.blocked_artists.iter().any(|held| held.id == entry.id) {
            self.blocked_artists.push(entry);
        }
    }

    pub fn unblock_artist(&mut self, id: &app_core::ArtistId) {
        self.blocked_artists.retain(|held| &held.id != id);
    }

    pub fn block_track(&mut self, entry: BlockedTrack) {
        if !self.blocked_tracks.iter().any(|held| held.id == entry.id) {
            self.blocked_tracks.push(entry);
        }
    }

    pub fn unblock_track(&mut self, id: &app_core::TrackId) {
        self.blocked_tracks.retain(|held| &held.id != id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One rebinding and one cleared action: what a user who has used the keyboard page
    /// has in their file.
    fn app_settings_shortcuts() -> ShortcutOverrides {
        ShortcutOverrides::from_iter([
            (
                "playback.play_pause",
                Some(app_keys::Shortcut::primary("space")),
            ),
            ("view.fullscreen", None),
        ])
    }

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
        assert!(settings.blocked_artists.is_empty());
        assert!(settings.blocked_tracks.is_empty());
        assert!(!settings.prefer_clean, "nothing is hidden out of the box");
        assert_eq!(
            settings.crossfade_secs,
            CrossfadeSecs::OFF,
            "a fresh install is gapless, not crossfaded"
        );
        assert!(
            !settings.allow_ai_tracks,
            "the AI filter is on out of the box: AI tracks do not play (D4)"
        );
        assert!(
            settings.keep_awake,
            "a playing album should not be interrupted by the screen locker"
        );
        assert!(
            !settings.loudness_leveling,
            "leveling is off out of the box: ReplayGain tags stay first choice"
        );
        assert_eq!(settings.loudness_target, LoudnessTarget::DEFAULT);
        assert_eq!(settings.loudness_target.lufs(), -14.0);
        assert_eq!(
            settings.equalizer,
            EqualizerSettings::flat(),
            "a fresh install plays flat, with the equalizer bypassed"
        );
        assert!(settings.equalizer.is_flat());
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

    /// The playback speed (phase 7h) is **not** persisted: it is live transport state
    /// like the sleep timer, and every launch starts at 1x (see
    /// `app_core::PlayerState::speed`). This is what would catch it being added to the
    /// file without the version bump and migration step that would then be due.
    #[test]
    fn the_playback_speed_is_not_part_of_the_settings_file() {
        let text = serde_json::to_string_pretty(&Settings::default()).unwrap();
        assert!(
            !text.contains("speed"),
            "the settings file must not carry a playback speed:\n{text}"
        );
        assert_eq!(
            CURRENT_VERSION, 13,
            "the version the parametric equalizer (phase 11) left it on: one step, and a \
             step is due again only when a field's meaning changes"
        );
    }

    /// The shortcut table is the user's own changes and nothing else — a fresh install
    /// writes an empty one rather than thirty-odd default chords, which is what lets a
    /// later version move a default.
    #[test]
    fn a_fresh_file_holds_no_shortcut_at_all() {
        let settings = Settings::default();
        assert!(settings.shortcuts.is_empty());
        let text = serde_json::to_string_pretty(&settings).unwrap();
        assert!(text.contains("\"shortcuts\": {}"), "{text}");
    }

    #[test]
    fn a_rebound_shortcut_round_trips_and_a_broken_one_is_dropped() {
        let settings = Settings {
            shortcuts: app_settings_shortcuts(),
            ..Settings::default()
        };
        let text = serde_json::to_string_pretty(&settings).unwrap();
        assert!(
            text.contains("\"playback.play_pause\": \"mod+space\""),
            "{text}"
        );
        assert!(text.contains("\"view.fullscreen\": null"), "{text}");
        assert_eq!(serde_json::from_str::<Settings>(&text).unwrap(), settings);

        let hand_edited: Settings =
            serde_json::from_str(r#"{"shortcuts": {"nav.home": "ctrl+wobble"}}"#).unwrap();
        assert!(
            hand_edited.sanitized().shortcuts.is_empty(),
            "a chord that is not a chord costs its own line, not the file"
        );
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
            serde_json::from_str(r#"{"quality": "low", "fade_curve": "linear"}"#).unwrap();
        assert_eq!(settings.quality, QualityPreference::Low);
    }

    #[test]
    fn a_crossfade_round_trips_and_a_hand_edited_one_is_clamped() {
        let settings = Settings {
            crossfade_secs: CrossfadeSecs::new(6),
            ..Settings::default()
        };
        let text = serde_json::to_string_pretty(&settings).unwrap();
        assert!(text.contains("\"crossfade_secs\": 6"), "{text}");
        assert_eq!(serde_json::from_str::<Settings>(&text).unwrap(), settings);

        let hand_edited: Settings = serde_json::from_str(r#"{"crossfade_secs": 99}"#).unwrap();
        assert_eq!(
            hand_edited.sanitized().crossfade_secs,
            CrossfadeSecs::new(CrossfadeSecs::MAX_SECS)
        );
    }

    #[test]
    fn a_loudness_target_round_trips_and_a_hand_edited_one_is_clamped() {
        let settings = Settings {
            loudness_leveling: true,
            loudness_target: LoudnessTarget::new(-18),
            ..Settings::default()
        };
        let text = serde_json::to_string_pretty(&settings).unwrap();
        assert!(text.contains("\"loudness_target\": -18"), "{text}");
        assert!(text.contains("\"loudness_leveling\": true"), "{text}");
        assert_eq!(serde_json::from_str::<Settings>(&text).unwrap(), settings);

        let hand_edited: Settings = serde_json::from_str(r#"{"loudness_target": -99}"#).unwrap();
        assert_eq!(
            hand_edited.sanitized().loudness_target,
            LoudnessTarget::new(LoudnessTarget::MIN_LUFS)
        );
    }

    #[test]
    fn an_equalizer_curve_round_trips_and_a_hand_edited_one_is_clamped() {
        let point = app_core::EqPoint::new(app_core::BandKind::Peak, 1_000.0, 6.0, 1.41, true);
        let settings = Settings {
            equalizer: EqualizerSettings::flat().with_point_updated(0, point),
            ..Settings::default()
        };
        let text = serde_json::to_string_pretty(&settings).unwrap();
        assert!(text.contains("\"preset\": \"custom\""), "{text}");
        assert_eq!(serde_json::from_str::<Settings>(&text).unwrap(), settings);
        assert_eq!(settings.equalizer.points().points[0].gain_db, 6.0);

        let hand_edited: Settings = serde_json::from_str(
            r#"{"equalizer": {"preset": "custom", "custom": {"points": [
                {"kind": "peak", "frequency_hz": 1000.0, "gain_db": 99.0, "q": 1.41, "enabled": true}
            ]}}}"#,
        )
        .unwrap();
        assert_eq!(
            hand_edited.sanitized().equalizer.points().points[0].gain_db,
            app_core::EqPoint::MAX_GAIN_DB
        );
    }

    /// Picking a preset must not throw the drawn curve away: the file keeps both, which is
    /// what makes Flat an A/B switch rather than a reset.
    #[test]
    fn a_preset_and_the_drawn_curve_are_both_persisted() {
        let point = app_core::EqPoint::new(app_core::BandKind::Peak, 250.0, 5.0, 1.41, true);
        let settings = Settings {
            equalizer: EqualizerSettings::flat()
                .with_point_updated(3, point)
                .with_preset(app_core::EqPreset::Vocal),
            ..Settings::default()
        };
        let text = serde_json::to_string_pretty(&settings).unwrap();
        let reloaded: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(reloaded.equalizer.preset, app_core::EqPreset::Vocal);
        assert_eq!(reloaded.equalizer.custom.points[3].gain_db, 5.0);
        assert_eq!(
            reloaded.equalizer.points(),
            app_core::EqPreset::Vocal.points().unwrap(),
            "the preset is what plays"
        );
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

    fn blocked_artist(id: &str, name: &str) -> BlockedArtist {
        BlockedArtist {
            id: app_core::ArtistId::new(id),
            name: name.to_string(),
        }
    }

    fn blocked_track(id: &str) -> BlockedTrack {
        BlockedTrack {
            id: app_core::TrackId::new(id),
            title: "Sea Fog".to_string(),
            artist_name: "Amber Static".to_string(),
        }
    }

    #[test]
    fn blocking_and_unblocking_an_artist_changes_the_catalog_filter() {
        let mut settings = Settings::default();
        assert!(settings.catalog_filter().is_pass_through());

        settings.block_artist(blocked_artist("a1", "Amber Static"));
        settings.block_track(blocked_track("t1"));
        let filter = settings.catalog_filter();
        assert!(filter.blocked.blocks_artist(&app_core::ArtistId::new("a1")));
        assert!(
            filter
                .blocked
                .blocks_track_id(&app_core::TrackId::new("t1"))
        );

        settings.unblock_artist(&app_core::ArtistId::new("a1"));
        settings.unblock_track(&app_core::TrackId::new("t1"));
        assert!(
            settings.catalog_filter().is_pass_through(),
            "unblocking everything must restore the unfiltered catalog"
        );
    }

    #[test]
    fn blocking_the_same_artist_twice_keeps_one_entry() {
        let mut settings = Settings::default();
        settings.block_artist(blocked_artist("a1", "Amber Static"));
        settings.block_artist(blocked_artist("a1", "Amber Static (dup)"));
        assert_eq!(settings.blocked_artists.len(), 1);
        assert_eq!(settings.blocked_artists[0].name, "Amber Static");
    }

    #[test]
    fn a_hand_edited_file_with_duplicate_or_empty_blocks_is_cleaned_up() {
        let settings = Settings {
            blocked_artists: vec![
                blocked_artist("a1", "Amber Static"),
                blocked_artist("a1", "Amber Static"),
                blocked_artist("", "nobody"),
            ],
            blocked_tracks: vec![blocked_track("t1"), blocked_track("t1")],
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(settings.blocked_artists.len(), 1);
        assert_eq!(settings.blocked_tracks.len(), 1);
    }

    #[test]
    fn the_prefer_clean_choice_reaches_the_filter() {
        let settings = Settings {
            prefer_clean: true,
            ..Settings::default()
        };
        let filter = settings.catalog_filter();
        assert!(filter.prefer_clean);
        assert!(!filter.is_pass_through());
    }

    #[test]
    fn the_block_list_round_trips_through_json_as_plain_ids() {
        let settings = Settings {
            blocked_artists: vec![blocked_artist("artist-dustbowl-radio", "Dustbowl Radio")],
            blocked_tracks: vec![blocked_track("track-sea-fog")],
            prefer_clean: true,
            keep_awake: false,
            ..Settings::default()
        };
        let text = serde_json::to_string_pretty(&settings).unwrap();
        assert!(text.contains("\"id\": \"artist-dustbowl-radio\""));
        assert_eq!(serde_json::from_str::<Settings>(&text).unwrap(), settings);
    }
}
