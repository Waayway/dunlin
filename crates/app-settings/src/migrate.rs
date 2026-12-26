use serde_json::{Map, Value};

use crate::settings::Settings;

/// The version `Settings` is written at today.
///
/// History, which is what `migrate` walks:
/// - **0** — no `version` field at all: the pre-versioning shape, with the quality
///   preference under `quality_preference` and spelled in the Rust variant's own case
///   (`"Max"`), and the cache budget under `cache_limit_mb`.
/// - **1** — `version: 1`, `quality` in snake case, ReplayGain still a plain
///   `replay_gain: bool` ("normalise per track, or not at all").
/// - **2** — `replay_gain` is the three-way [`app_core::ReplayGainMode`] and
///   `output_rate_policy` exists; `integrations` is four bools.
/// - **3** — `integrations` is the whole
///   [`integration_config::IntegrationsConfig`], one table per integration, so the
///   advanced keys (a self-hosted ListenBrainz URL, the MPRIS bus name, the scrobble
///   retry policy) are in the file next to the flag that turns the integration on.
/// - **4** — today: `now_playing_tab` exists (which tab the Now Playing view's
///   right-hand panel last showed). No value in an older file needs renaming or
///   reshaping — `#[serde(default)]` already gives a file from any earlier version
///   the current default ([`app_settings::NowPlayingTab::Lyrics`](crate::NowPlayingTab))
///   — so there is no `upgrade_3_to_4`, only the version bump itself.
/// - **5** — `volume` exists, the volume slider's **position** on the dB curve
///   (`app_core::volume`). No earlier version persisted a volume at all — every run
///   started at unity gain — so there is no old linear value to convert and no
///   `upgrade_4_to_5`: a file from any earlier version gets
///   `app_core::volume::DEFAULT_POSITION` (0.7, i.e. -18 dB) from `#[serde(default)]`.
///   Had a gain been stored, this is where it would have been turned into the equivalent
///   position with `gain_to_position`, to keep the level the user had.
/// - **6** — `track_sorts` exists, the per-list sort choice
///   ([`TrackSorts`](crate::TrackSorts)). Nothing was stored before it, so an older
///   file gets the empty map from `#[serde(default)]` and every list opens in its own
///   order: no `upgrade_5_to_6`, only the version bump.
/// - **7** — `blocked_artists`, `blocked_tracks`, `prefer_clean` and
///   `keep_awake` exist (the block list and the two playback opinions that go with it).
///   Again purely additive — an older file gets two empty lists, `prefer_clean: false`
///   and `keep_awake: true` from `Default` — so there is no `upgrade_6_to_7`.
/// - **8** — `crossfade_secs` exists, the overlap between two tracks in whole
///   seconds ([`app_core::CrossfadeSecs`]). Additive again: an older file gets `0`, i.e.
///   the gapless boundary it already had, so there is no `upgrade_7_to_8`.
/// - **9** — `allow_ai_tracks` exists (D4's AI filter). Additive as well, and the
///   default an older file gets from `Default` (`false`, AI tracks kept out of playback)
///   is the behaviour the owner asked for, so there is no `upgrade_8_to_9` either.
/// - **10** — `loudness_leveling` and `loudness_target` exist (EBU R128 leveling
///   of tracks TIDAL has no ReplayGain tag for, [`app_core::LoudnessTarget`]). Additive
///   once more: an older file gets `false` and -14 LUFS from `Default`, i.e. leveling
///   off, which is the only safe upgrade — the measurements it needs do not exist yet on
///   an older install, and switching it on behind the user's back would change how a
///   library already tuned with ReplayGain and a pre-amp sounds. So there is no
///   `upgrade_9_to_10`, only the version bump.
/// - **11** — `equalizer` exists, the ten-band equalizer's chosen preset together
///   with the curve drawn by hand ([`app_core::EqualizerSettings`]). Additive once more,
///   and the default an older file gets from `Default` is Flat — which the engine
///   bypasses bit for bit, so an upgraded install sounds exactly as it did before. Flat
///   is also the only answer available: no earlier version stored a curve, so there is
///   nothing to convert and inventing one would re-voice someone's whole library. Hence
///   no `upgrade_10_to_11`, only the version bump.
/// - **12** — `shortcuts` exists, the keyboard shortcuts the user rebound or
///   cleared ([`crate::ShortcutOverrides`]). Additive, and additive in a way that matters
///   more than usual: the table holds **only** the user's own changes, so an older file
///   gets an empty one and keeps exactly the keyboard it had — every default, including
///   any default a later version moves. There is nothing to convert (no earlier version
///   let the keyboard be changed at all), so there is no `upgrade_11_to_12`, only the
///   version bump. A chord in the table that is not a chord costs its own entry and
///   nothing else, which is `ShortcutOverrides`' own reader rather than a step here.
/// - **13** — the ten-band equalizer's `equalizer.custom` (ten whole-dB gains,
///   one per fixed ISO centre) becomes [`app_core::ParametricEq`]'s `points` list, and
///   `equalizer.preamp_db` exists next to it. `upgrade_12_to_13` turns each of the ten
///   old gains into a peak point at that centre and the old shared Q, so a v12 custom
///   curve plays exactly as it did (the new point list designs the same ten filters);
///   the pre-amp has nothing to come from, so it starts at 0 dB. The six named presets
///   needed no data migration — [`app_core::EqPreset::points`] already resolves them to
///   the same ten centres — only the version bump their own shape rides along with.
/// - **14** — today: `equalizer.auto_headroom` exists — whether the engine turns the
///   whole signal down by the curve's own peak boost before the bands, versus letting a
///   boosted band keep its own gain and leaving clipping to the engine's own peak
///   limiter instead. Additive, and the default an older file gets from `Default` is
///   `false`: every file through v13 was written when the engine had no other choice
///   but what `true` means today, so leaving it off is not "forgetting" anything that
///   file ever asked for — it is the fix for the very complaint that prompted this
///   version ("it gets quieter when i push eq up"). Hence no `upgrade_13_to_14`, only
///   the version bump.
/// - **15** — `output_equalizers` exists — a per-output equalizer profile,
///   keyed by [`app_core::OutputKey`] ([`app_core::OutputEq`]), so the car and the
///   headphones no longer have to share one curve. Additive and empty by default: an
///   older file (which has never named an output at all) gets the empty map from
///   `#[serde(default)]`, and every output keeps playing `equalizer` exactly as it did —
///   there is nothing to migrate `equalizer` *into* a per-output slot, since no earlier
///   version distinguished one output from another. Hence no `upgrade_14_to_15`, only
///   the version bump.
/// - **16** — today: `buffer_ahead` exists ([`app_core::BufferAhead`], D17/phase 22a).
///   Unlike every additive field above, an older file does **not** land on the
///   behaviour it already had: `#[serde(default)]` gives it [`app_core::BufferAhead`]'s
///   own `Default`, which is `Long`, same as a fresh install. This is the one
///   deliberate exception to "an upgrade must not change how an existing install
///   behaves behind the user's back" — see D17: the owner asked for this change
///   himself, for exactly the installs it affects, so there is no `upgrade_15_to_16`
///   either, but for the opposite reason: not because there is nothing to carry over,
///   but because carrying over the old behaviour is not what was asked for.
/// - **18** — today: `autoplay` exists (phase 25/D18): when a queue runs out (repeat
///   off, nothing queued after the current track), keep playing recommendations seeded
///   from it instead of stopping. Additive, and an older file lands on `true`: unlike
///   v17's `audio_cache`, this one **is** meant to change an existing install's
///   behaviour, not just a fresh one's — "stop at the end of the playlist" was never a
///   choice anyone made on purpose, it was simply what every earlier version did, so
///   there is no `upgrade_17_to_18` either, but for the same reason v16's `buffer_ahead`
///   had none: the owner asked for the new behaviour everywhere, not only on new
///   installs.
/// - **17** — `audio_cache` exists ([`app_core::AudioCacheSettings`],
///   D17/phase 22b): whether the local track cache is on, and the size it is capped at.
///   Additive and, unlike v16's `buffer_ahead`, back to the usual rule — an older file
///   gets `AudioCacheSettings::default()` (`enabled: false`, `limit: FiveGb`) from
///   `#[serde(default)]`, which is exactly the behaviour it already had (no cache at
///   all): caching is the owner's own opt-in for builds he makes himself, never a
///   release default an unrelated install should wake up with. Hence no
///   `upgrade_16_to_17`, only the version bump.
pub const CURRENT_VERSION: u32 = 18;

/// Upgrades a parsed settings document to [`CURRENT_VERSION`] and deserialises it.
///
/// Returns `None` only when the document is not an object at all (`"null"`, `"[]"`, a
/// bare number) or when a field holds a type no version of this file ever used — i.e.
/// when the file is corrupt rather than merely old. A field this build does not know —
/// typically a newer build's, since the owner runs several branches — lands in
/// [`Settings::extra`] rather than being discarded, and rides back out unchanged on the
/// next save; only `version` itself is always stamped to [`CURRENT_VERSION`], since that
/// is this build's honest claim about the shape it just wrote.
pub fn migrate(document: Value) -> Option<Settings> {
    let mut object = match document {
        Value::Object(object) => object,
        _ => return None,
    };

    let version = object
        .get("version")
        .and_then(Value::as_u64)
        .unwrap_or(0)
        .min(u32::MAX as u64) as u32;

    if version < 1 {
        upgrade_0_to_1(&mut object);
    }
    if version < 2 {
        upgrade_1_to_2(&mut object);
    }
    if version < 3 {
        upgrade_2_to_3(&mut object);
    }
    if version < 13 {
        upgrade_12_to_13(&mut object);
    }
    object.insert("version".to_string(), Value::from(CURRENT_VERSION));

    serde_json::from_value::<Settings>(Value::Object(object))
        .ok()
        .map(Settings::sanitized)
}

/// v0 spelled the key `quality_preference` and the value in the variant's own case.
fn upgrade_0_to_1(object: &mut Map<String, Value>) {
    if let Some(value) = object.remove("quality_preference") {
        let renamed = match value.as_str() {
            Some(name) => Value::from(name.to_ascii_lowercase()),
            None => value,
        };
        object.entry("quality").or_insert(renamed);
    }
    if let Some(value) = object.remove("cache_limit_mb") {
        object.entry("image_cache_mb").or_insert(value);
    }
}

/// v1's `replay_gain` was a bool: on meant per-track normalisation.
fn upgrade_1_to_2(object: &mut Map<String, Value>) {
    if let Some(Value::Bool(enabled)) = object.get("replay_gain").cloned() {
        object.insert(
            "replay_gain".to_string(),
            Value::from(if enabled { "track" } else { "off" }),
        );
    }
}

/// v2's `integrations` was four bools (`{"mpris": true, "lastfm": false, …}`); v3 is the
/// whole `IntegrationsConfig`, where each of those is the `enabled` field of that
/// integration's own table. The user's choices are what has to survive, so each bool
/// becomes `{"enabled": <bool>}` and every other key of the table takes its default.
///
/// `discord` was the UI's name for it; the config's table is `presence`, because that is
/// what Discord calls the feature.
fn upgrade_2_to_3(object: &mut Map<String, Value>) {
    let Some(Value::Object(flags)) = object.get("integrations").cloned() else {
        return;
    };
    let mut tables = Map::new();
    for (flag, table) in [
        ("mpris", "mpris"),
        ("lastfm", "lastfm"),
        ("listenbrainz", "listenbrainz"),
        ("discord", "presence"),
    ] {
        if let Some(Value::Bool(enabled)) = flags.get(flag) {
            let mut fields = Map::new();
            fields.insert("enabled".to_string(), Value::Bool(*enabled));
            tables.insert(table.to_string(), Value::Object(fields));
        }
    }
    object.insert("integrations".to_string(), Value::Object(tables));
}

/// Through v12 `equalizer.custom` was ten whole-dB gains, one per fixed ISO centre,
/// sharing one Q of 1.41 ([`app_core::EQ_BAND_CENTRES_HZ`], [`app_core::EQ_BAND_Q`]). From
/// v13 it is [`app_core::ParametricEq`]'s `points` list, so each of the ten gains
/// becomes a peak point at that same centre and Q — the identical ten filters, just
/// spelled out as points rather than an implicit index. `equalizer.preamp_db` is new in
/// v13 too; nothing before it had a pre-amp to carry over, so it starts at 0 dB
/// (`#[serde(default)]` would already give a missing field 0.0, but it is written
/// explicitly here so a file that round-trips through this upgrade is complete on its
/// own).
fn upgrade_12_to_13(object: &mut Map<String, Value>) {
    const CENTRES_HZ: [f64; 10] = [
        31.5, 63.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
    ];
    const Q: f64 = 1.41;

    let Some(Value::Object(mut equalizer)) = object.get("equalizer").cloned() else {
        return;
    };
    let Some(Value::Array(gains)) = equalizer.get("custom").cloned() else {
        return;
    };
    let points: Vec<Value> = gains
        .iter()
        .zip(CENTRES_HZ)
        .filter_map(|(gain, frequency_hz)| {
            let gain_db = gain.as_f64()?;
            Some(serde_json::json!({
                "kind": "peak",
                "frequency_hz": frequency_hz,
                "gain_db": gain_db,
                "q": Q,
                "enabled": true,
            }))
        })
        .collect();
    equalizer.insert(
        "custom".to_string(),
        serde_json::json!({ "points": points }),
    );
    equalizer
        .entry("preamp_db")
        .or_insert_with(|| Value::from(0.0));
    object.insert("equalizer".to_string(), Value::Object(equalizer));
}

#[cfg(test)]
mod tests {
    use app_core::{OutputRatePolicy, QualityPreference, ReplayGainMode};
    use integration_config::IntegrationsConfig;

    use super::*;
    use crate::theme_choice::ThemeChoice;

    fn parse(text: &str) -> Option<Settings> {
        migrate(serde_json::from_str(text).ok()?)
    }

    #[test]
    fn a_version_0_file_upgrades_its_renamed_and_recased_fields() {
        let settings = parse(
            r#"{
                "quality_preference": "Lossless",
                "cache_limit_mb": 250,
                "replay_gain": true,
                "theme": "dark"
            }"#,
        )
        .expect("a v0 file is old, not corrupt");
        assert_eq!(settings.version, CURRENT_VERSION);
        assert_eq!(settings.quality, QualityPreference::Lossless);
        assert_eq!(settings.image_cache_mb, 250);
        assert_eq!(settings.replay_gain, ReplayGainMode::Track);
        assert_eq!(settings.theme, ThemeChoice::Dark);
        // Not in a v0 file at all: the current default.
        assert_eq!(settings.output_rate_policy, OutputRatePolicy::Native);
    }

    #[test]
    fn a_version_1_file_upgrades_the_replay_gain_bool() {
        let on = parse(r#"{"version": 1, "quality": "high", "replay_gain": true}"#).unwrap();
        assert_eq!(on.replay_gain, ReplayGainMode::Track);
        assert_eq!(on.quality, QualityPreference::High);

        let off = parse(r#"{"version": 1, "replay_gain": false}"#).unwrap();
        assert_eq!(off.replay_gain, ReplayGainMode::Off);
    }

    #[test]
    fn a_version_2_file_turns_its_four_integration_bools_into_tables() {
        let settings = parse(
            r#"{
                "version": 2,
                "integrations": {
                    "mpris": false,
                    "lastfm": true,
                    "listenbrainz": true,
                    "discord": false
                }
            }"#,
        )
        .expect("a v2 file is old, not corrupt");
        assert!(!settings.integrations.mpris.enabled);
        assert!(settings.integrations.lastfm.enabled);
        assert!(settings.integrations.listenbrainz.enabled);
        // The UI called it "discord"; the config table is `presence`.
        assert!(!settings.integrations.presence.enabled);
        // Everything the four bools said nothing about is the default.
        assert_eq!(
            settings.integrations.listenbrainz.base_url,
            IntegrationsConfig::default().listenbrainz.base_url
        );
        assert_eq!(
            settings.integrations.mpris.bus_name_suffix,
            IntegrationsConfig::default().mpris.bus_name_suffix
        );
    }

    #[test]
    fn a_version_2_file_that_set_only_one_flag_keeps_the_defaults_for_the_rest() {
        let settings = parse(r#"{"version": 2, "integrations": {"listenbrainz": true}}"#).unwrap();
        assert!(settings.integrations.listenbrainz.enabled);
        // MPRIS is on by default and the v2 file did not turn it off.
        assert!(settings.integrations.mpris.enabled);
        assert!(!settings.integrations.lastfm.enabled);
    }

    #[test]
    fn a_version_2_file_without_an_integrations_table_migrates_to_the_defaults() {
        let settings = parse(r#"{"version": 2, "quality": "high"}"#).unwrap();
        assert_eq!(settings.integrations, IntegrationsConfig::default());
    }

    #[test]
    fn a_version_3_file_keeps_its_advanced_integration_keys() {
        let settings = parse(
            r#"{
                "version": 3,
                "integrations": {
                    "listenbrainz": {"enabled": true, "base_url": "http://localhost:8100"},
                    "presence": {"enabled": true, "timestamps": "remaining"}
                }
            }"#,
        )
        .unwrap();
        assert_eq!(
            settings.integrations.listenbrainz.base_url,
            "http://localhost:8100"
        );
        assert!(settings.integrations.presence.enabled);
        assert_eq!(
            settings.integrations.presence.timestamps,
            integration_config::TimestampMode::Remaining
        );
    }

    #[test]
    fn a_version_3_file_without_now_playing_tab_gets_the_default_and_the_bumped_version() {
        let settings =
            parse(r#"{"version": 3, "quality": "high"}"#).expect("a v3 file is old, not corrupt");
        assert_eq!(
            settings.now_playing_tab,
            crate::now_playing_tab::NowPlayingTab::Lyrics
        );
        assert_eq!(settings.version, CURRENT_VERSION);
    }

    #[test]
    fn a_file_from_before_the_db_slider_gets_the_default_volume() {
        // Nothing before v5 stored a volume, so there is no level to keep: an old file
        // lands on the fresh-install position (-18 dB), not on silence and not on unity.
        for text in [
            r#"{"version": 4, "quality": "high"}"#,
            r#"{"version": 1, "replay_gain": true}"#,
            "{}",
        ] {
            let settings = parse(text).expect("an old file is old, not corrupt");
            assert_eq!(
                settings.volume,
                app_core::volume::DEFAULT_POSITION,
                "{text}"
            );
            assert_eq!(settings.version, CURRENT_VERSION);
        }
    }

    #[test]
    fn a_v5_file_keeps_the_position_it_stored() {
        let settings = parse(r#"{"version": 5, "volume": 0.25}"#).unwrap();
        assert_eq!(settings.volume, 0.25);
        assert_eq!(app_core::volume_label(settings.volume), "-45 dB");
        // Mute survives a restart as mute, not as "forgot to save".
        assert_eq!(
            parse(r#"{"version": 5, "volume": 0.0}"#).unwrap().volume,
            0.0
        );
    }

    #[test]
    fn a_file_from_before_the_sort_menus_has_no_remembered_sort() {
        // v6 added `track_sorts`; nothing before it stored a sort, so an older file
        // opens every list in the list's own order rather than in some default sort.
        for text in [
            r#"{"version": 5, "volume": 0.5}"#,
            r#"{"version": 2}"#,
            "{}",
        ] {
            let settings = parse(text).expect("an old file is old, not corrupt");
            assert!(settings.track_sorts.is_empty(), "{text}");
            assert_eq!(settings.version, CURRENT_VERSION);
        }
    }

    #[test]
    fn a_v6_file_keeps_the_sorts_it_stored_and_gets_the_block_defaults() {
        // v7 added the block list, `prefer_clean` and `keep_awake`. A v6 file has to
        // keep its sorts and land on "nothing blocked, stay awake while playing".
        let settings = parse(
            r#"{
                "version": 6,
                "track_sorts": {"playlist:abc": {"field": "duration", "direction": "ascending"}}
            }"#,
        )
        .expect("a v6 file is old, not corrupt");
        assert_eq!(
            settings
                .track_sorts
                .get(&app_catalog::TrackListKind::Playlist.list_id("abc")),
            app_catalog::TrackSort {
                field: Some(app_catalog::SortField::Duration),
                direction: app_catalog::SortDirection::Ascending,
            }
        );
        assert!(settings.blocked_artists.is_empty());
        assert!(settings.blocked_tracks.is_empty());
        assert!(!settings.prefer_clean);
        assert!(settings.keep_awake);
        assert_eq!(settings.version, CURRENT_VERSION);
    }

    #[test]
    fn a_v7_file_keeps_the_artists_and_tracks_it_blocked() {
        let settings = parse(
            r#"{
                "version": 7,
                "blocked_artists": [{"id": "artist-1", "name": "Dustbowl Radio"}],
                "blocked_tracks": [
                    {"id": "track-1", "title": "Sea Fog", "artist_name": "Amber Static"}
                ],
                "prefer_clean": true,
                "keep_awake": false
            }"#,
        )
        .unwrap();
        assert_eq!(settings.blocked_artists.len(), 1);
        assert_eq!(settings.blocked_artists[0].name, "Dustbowl Radio");
        assert_eq!(settings.blocked_tracks.len(), 1);
        assert!(settings.prefer_clean);
        assert!(!settings.keep_awake);
        assert!(
            settings
                .catalog_filter()
                .blocked
                .blocks_artist(&app_core::ArtistId::new("artist-1"))
        );
    }

    /// v8 added `crossfade_secs`. Every older file has to land on "off": the boundary
    /// those versions actually played was gapless, and turning a crossfade on behind the
    /// user's back would change how their library sounds.
    #[test]
    fn a_file_from_before_the_crossfade_is_still_gapless() {
        for text in [
            r#"{"version": 7, "keep_awake": false}"#,
            r#"{"version": 4, "quality": "high"}"#,
            "{}",
        ] {
            let settings = parse(text).expect("an old file is old, not corrupt");
            assert_eq!(
                settings.crossfade_secs,
                app_core::CrossfadeSecs::OFF,
                "{text}"
            );
            assert_eq!(settings.version, CURRENT_VERSION);
        }
    }

    #[test]
    fn a_v8_file_keeps_the_crossfade_it_stored_and_clamps_an_impossible_one() {
        let settings = parse(r#"{"version": 8, "crossfade_secs": 9}"#).unwrap();
        assert_eq!(settings.crossfade_secs.secs(), 9);
        let clamped = parse(r#"{"version": 8, "crossfade_secs": 120}"#).unwrap();
        assert_eq!(
            clamped.crossfade_secs.secs(),
            app_core::CrossfadeSecs::MAX_SECS
        );
    }

    /// v9 added `allow_ai_tracks`. Every older file has to land on "AI tracks do not
    /// play" (D4): it is the answer the owner asked for out of the box, and the one a
    /// fresh install gets, so an upgrade must not silently start playing them.
    #[test]
    fn a_file_from_before_the_ai_filter_keeps_ai_tracks_out_of_playback() {
        for text in [
            r#"{"version": 8, "crossfade_secs": 5}"#,
            r#"{"version": 7, "prefer_clean": true}"#,
            "{}",
        ] {
            let settings = parse(text).expect("an old file is old, not corrupt");
            assert!(!settings.allow_ai_tracks, "{text}");
            assert!(!settings.catalog_filter().allow_ai, "{text}");
            assert_eq!(settings.version, CURRENT_VERSION);
        }
    }

    #[test]
    fn a_v9_file_keeps_the_ai_answer_it_stored() {
        let settings = parse(r#"{"version": 9, "allow_ai_tracks": true}"#).unwrap();
        assert!(settings.allow_ai_tracks);
        assert!(settings.catalog_filter().allow_ai);
    }

    /// v10 added `loudness_leveling` and `loudness_target`. Every older file has to land
    /// on "off, aiming at -14": nothing on an older install has been measured yet, and
    /// turning leveling on behind the user's back would change how their library sounds.
    #[test]
    fn a_file_from_before_loudness_leveling_has_it_switched_off() {
        for text in [
            r#"{"version": 9, "allow_ai_tracks": true}"#,
            r#"{"version": 8, "crossfade_secs": 5}"#,
            r#"{"version": 1, "replay_gain": true}"#,
            "{}",
        ] {
            let settings = parse(text).expect("an old file is old, not corrupt");
            assert!(!settings.loudness_leveling, "{text}");
            assert_eq!(
                settings.loudness_target,
                app_core::LoudnessTarget::DEFAULT,
                "{text}"
            );
            assert_eq!(settings.version, CURRENT_VERSION);
        }
    }

    #[test]
    fn a_v10_file_keeps_the_leveling_choice_it_stored() {
        let settings =
            parse(r#"{"version": 10, "loudness_leveling": true, "loudness_target": -18}"#).unwrap();
        assert!(settings.loudness_leveling);
        assert_eq!(settings.loudness_target, app_core::LoudnessTarget::new(-18));
        // ReplayGain is untouched by it: tags still come first.
        assert_eq!(settings.replay_gain, ReplayGainMode::Track);
    }

    /// v11 added `equalizer`. Every older file has to land on Flat: nothing before it
    /// stored a curve, Flat is what the engine bypasses bit for bit, and any other answer
    /// would re-voice a library because its owner installed an update.
    #[test]
    fn a_file_from_before_the_equalizer_is_flat() {
        for text in [
            r#"{"version": 10, "loudness_leveling": true}"#,
            r#"{"version": 8, "crossfade_secs": 5}"#,
            r#"{"version": 1, "replay_gain": true}"#,
            "{}",
        ] {
            let settings = parse(text).expect("an old file is old, not corrupt");
            assert_eq!(
                settings.equalizer,
                app_core::EqualizerSettings::flat(),
                "{text}"
            );
            assert!(settings.equalizer.is_flat(), "{text}");
            assert_eq!(settings.version, CURRENT_VERSION);
        }
    }

    #[test]
    fn a_v11_file_keeps_the_preset_and_the_curve_it_stored() {
        let settings = parse(
            r#"{
                "version": 11,
                "equalizer": {"preset": "custom", "custom": [6, 5, 3, 1, 0, 0, 0, 0, -2, -3]}
            }"#,
        )
        .unwrap();
        assert_eq!(settings.equalizer.preset, app_core::EqPreset::Custom);
        assert_eq!(settings.equalizer.points().points[0].gain_db, 6.0);
        assert_eq!(settings.equalizer.points().points[9].gain_db, -3.0);
        assert!(!settings.equalizer.is_flat());

        // A named preset is kept as the preset, with the drawn curve underneath it.
        let named = parse(
            r#"{
                "version": 11,
                "equalizer": {"preset": "rock", "custom": [6, 0, 0, 0, 0, 0, 0, 0, 0, 0]}
            }"#,
        )
        .unwrap();
        assert_eq!(named.equalizer.preset, app_core::EqPreset::Rock);
        assert_eq!(
            named.equalizer.points(),
            app_core::EqPreset::Rock.points().unwrap()
        );
        assert_eq!(named.equalizer.custom.points[0].gain_db, 6.0);
    }

    /// v12 added `shortcuts`. Every older file has to land on "nothing overridden", which
    /// is not merely the default but the *only* safe answer: it is what keeps the whole
    /// default keyboard — including any default a later version moves — working for
    /// someone who never asked for a change.
    #[test]
    fn a_file_from_before_the_shortcut_editor_keeps_the_default_keyboard() {
        for text in [
            r#"{"version": 11, "equalizer": {"preset": "rock"}}"#,
            r#"{"version": 7, "prefer_clean": true}"#,
            r#"{"version": 1, "replay_gain": true}"#,
            "{}",
        ] {
            let settings = parse(text).expect("an old file is old, not corrupt");
            assert!(settings.shortcuts.is_empty(), "{text}");
            assert_eq!(settings.version, CURRENT_VERSION);
        }
    }

    #[test]
    fn a_v12_file_keeps_the_shortcuts_it_stored() {
        let settings = parse(
            r#"{
                "version": 12,
                "shortcuts": {
                    "playback.play_pause": "Ctrl+Space",
                    "view.fullscreen": null,
                    "playback.next": "nonsense"
                }
            }"#,
        )
        .unwrap();
        let stored: Vec<_> = settings.shortcuts.entries().collect();
        assert_eq!(
            stored,
            vec![
                (
                    "playback.play_pause",
                    Some(app_keys::Shortcut::primary("space"))
                ),
                ("view.fullscreen", None),
            ],
            "a rebinding and a cleared action survive; a chord that is not a chord does not"
        );
    }

    /// The last five steps walked together, because they were written on separate
    /// branches and met here: a v7 file has to pick up *every* new default, a v8 file all
    /// but the crossfade it chose, a v9 file the loudness pair, the equalizer and the
    /// keyboard, a v10 file the equalizer and the keyboard, a v11 file only the keyboard,
    /// and a v12 file nothing — and none of the six may lose a field the file did store.
    #[test]
    fn the_v7_to_v12_ladder_fills_in_each_new_field_and_loses_nothing() {
        // Everything older than v8 knows about, so "nothing lost" is a real claim.
        let kept = r#"
            "quality": "lossless",
            "output_rate_policy": {"fixed": 96000},
            "replay_gain": "album",
            "replay_gain_pre_amp_db": -3.0,
            "volume": 0.4,
            "theme": "light",
            "image_cache_mb": 250,
            "restore_queue": false,
            "now_playing_tab": "queue",
            "track_sorts": {"album:a1": {"field": "title", "direction": "descending"}},
            "blocked_artists": [{"id": "artist-1", "name": "Dustbowl Radio"}],
            "blocked_tracks": [
                {"id": "track-1", "title": "Sea Fog", "artist_name": "Amber Static"}
            ],
            "prefer_clean": true,
            "keep_awake": false,
            "integrations": {"listenbrainz": {"enabled": true}}
        "#;
        let at = |version: u32, newer: &str| {
            parse(&format!(r#"{{"version": {version}, {kept} {newer}}}"#))
                .expect("an old file is old, not corrupt")
        };

        let v7 = at(7, "");
        let v8 = at(8, r#", "crossfade_secs": 6"#);
        let v9 = at(9, r#", "crossfade_secs": 6, "allow_ai_tracks": true"#);
        let v10 = at(
            10,
            r#", "crossfade_secs": 6, "allow_ai_tracks": true,
               "loudness_leveling": true, "loudness_target": -18"#,
        );
        let v11 = at(
            11,
            r#", "crossfade_secs": 6, "allow_ai_tracks": true,
               "loudness_leveling": true, "loudness_target": -18,
               "equalizer": {"preset": "custom", "custom": [4,3,0,0,0,0,0,0,0,-2]}"#,
        );
        let v12 = at(
            12,
            r#", "crossfade_secs": 6, "allow_ai_tracks": true,
               "loudness_leveling": true, "loudness_target": -18,
               "equalizer": {"preset": "custom", "custom": [4,3,0,0,0,0,0,0,0,-2]},
               "shortcuts": {"playback.play_pause": "ctrl+space"}"#,
        );

        // The new field of each step, defaulted for the versions that predate it.
        assert_eq!(v7.crossfade_secs, app_core::CrossfadeSecs::OFF);
        assert!(!v7.allow_ai_tracks);
        assert!(!v7.loudness_leveling);
        assert!(v7.equalizer.is_flat());
        assert_eq!(v8.crossfade_secs, app_core::CrossfadeSecs::new(6));
        assert!(!v8.allow_ai_tracks);
        assert!(!v8.loudness_leveling);
        assert!(v8.equalizer.is_flat());
        assert_eq!(v9.crossfade_secs, app_core::CrossfadeSecs::new(6));
        assert!(v9.allow_ai_tracks);
        assert!(!v9.loudness_leveling);
        assert!(v9.equalizer.is_flat());
        assert_eq!(
            v9.loudness_target,
            app_core::LoudnessTarget::DEFAULT,
            "a file from before the target existed aims at -14"
        );
        assert_eq!(v10.crossfade_secs, app_core::CrossfadeSecs::new(6));
        assert!(v10.allow_ai_tracks);
        assert!(v10.loudness_leveling);
        assert_eq!(v10.loudness_target, app_core::LoudnessTarget::new(-18));
        assert_eq!(
            v10.equalizer,
            app_core::EqualizerSettings::flat(),
            "a file from before the equalizer plays flat"
        );
        assert_eq!(v11.loudness_target, app_core::LoudnessTarget::new(-18));
        assert_eq!(v11.equalizer.preset, app_core::EqPreset::Custom);
        assert_eq!(v11.equalizer.points().points[0].gain_db, 4.0);
        assert_eq!(v11.equalizer.points().points[9].gain_db, -2.0);
        for (version, settings) in [(7, &v7), (8, &v8), (9, &v9), (10, &v10), (11, &v11)] {
            assert!(
                settings.shortcuts.is_empty(),
                "v{version} predates the shortcut editor and must keep every default key"
            );
        }
        assert_eq!(
            v12.shortcuts.entries().collect::<Vec<_>>(),
            vec![(
                "playback.play_pause",
                Some(app_keys::Shortcut::primary("space"))
            )],
            "a v12 file keeps the one shortcut its owner moved"
        );

        // …and every older field survives all six steps unchanged.
        for (version, settings) in [
            (7, &v7),
            (8, &v8),
            (9, &v9),
            (10, &v10),
            (11, &v11),
            (12, &v12),
        ] {
            let at = |what: &str| format!("v{version} lost {what}");
            assert_eq!(settings.version, CURRENT_VERSION, "{}", at("its version"));
            assert_eq!(
                settings.quality,
                QualityPreference::Lossless,
                "{}",
                at("quality")
            );
            assert_eq!(
                settings.output_rate_policy,
                OutputRatePolicy::Fixed(96_000),
                "{}",
                at("the rate policy")
            );
            assert_eq!(
                settings.replay_gain,
                ReplayGainMode::Album,
                "{}",
                at("the ReplayGain mode")
            );
            assert_eq!(
                settings.replay_gain_pre_amp_db,
                -3.0,
                "{}",
                at("the pre-amp")
            );
            assert_eq!(settings.volume, 0.4, "{}", at("the volume position"));
            assert_eq!(settings.theme, ThemeChoice::Light, "{}", at("the theme"));
            assert_eq!(settings.image_cache_mb, 250, "{}", at("the cache budget"));
            assert!(!settings.restore_queue, "{}", at("restore_queue"));
            assert_eq!(
                settings.now_playing_tab,
                crate::now_playing_tab::NowPlayingTab::Queue,
                "{}",
                at("the Now Playing tab")
            );
            assert_eq!(
                settings
                    .track_sorts
                    .get(&app_catalog::TrackListKind::Album.list_id("a1")),
                app_catalog::TrackSort {
                    field: Some(app_catalog::SortField::Title),
                    direction: app_catalog::SortDirection::Descending,
                },
                "{}",
                at("its sort")
            );
            assert_eq!(
                settings.blocked_artists.len(),
                1,
                "{}",
                at("a blocked artist")
            );
            assert_eq!(
                settings.blocked_artists[0].name,
                "Dustbowl Radio",
                "{}",
                at("a blocked artist's name")
            );
            assert_eq!(
                settings.blocked_tracks.len(),
                1,
                "{}",
                at("a blocked track")
            );
            assert!(settings.prefer_clean, "{}", at("prefer_clean"));
            assert!(!settings.keep_awake, "{}", at("keep_awake"));
            assert!(
                settings.integrations.listenbrainz.enabled,
                "{}",
                at("a ListenBrainz flag")
            );
        }
    }

    /// A real pre-phase-11 file: the ten-band equalizer's own on-disk shape, "Rock"
    /// drawn over with one hand-moved band. The migrated curve has to design the exact
    /// same ten filters — same centres, same Q, same gains — just as points instead of
    /// an implicit index, and the pre-amp it never had starts at 0 dB.
    #[test]
    fn a_v12_equalizer_curve_migrates_to_the_same_ten_filters_as_points() {
        let settings = parse(
            r#"{
                "version": 12,
                "equalizer": {
                    "preset": "custom",
                    "custom": [5, 4, 1, -2, -2, -1, 2, 4, 5, 4]
                }
            }"#,
        )
        .expect("a v12 file is old, not corrupt");
        assert_eq!(settings.version, CURRENT_VERSION);
        assert_eq!(settings.equalizer.preset, app_core::EqPreset::Custom);
        assert_eq!(settings.equalizer.preamp_db, 0.0);

        let points = settings.equalizer.points().points;
        assert_eq!(points.len(), 10, "the old file drew all ten bands");
        let old_gains = [5.0, 4.0, 1.0, -2.0, -2.0, -1.0, 2.0, 4.0, 5.0, 4.0];
        for (point, (centre, gain)) in points
            .iter()
            .zip(app_core::EQ_BAND_CENTRES_HZ.into_iter().zip(old_gains))
        {
            assert_eq!(point.kind, app_core::BandKind::Peak);
            assert_eq!(point.frequency_hz, centre);
            assert_eq!(point.gain_db, gain);
            assert_eq!(point.q, app_core::EQ_BAND_Q);
            assert!(point.enabled);
        }
    }

    /// v14 added `equalizer.auto_headroom`. Every older file — including a v13 one,
    /// which already had an equalizer but not this flag — has to land on `false`: the
    /// engine's one and only behaviour through v13 is what `true` means today, so a
    /// file written under that behaviour is not owed it back, and `false` is the fix the
    /// owner actually asked for.
    #[test]
    fn a_file_from_before_auto_headroom_existed_has_it_switched_off() {
        for text in [
            r#"{"version": 13, "equalizer": {"preset": "rock", "preamp_db": -2.0}}"#,
            r#"{"version": 12, "equalizer": {"preset": "custom", "custom": [6,0,0,0,0,0,0,0,0,0]}}"#,
            r#"{"version": 8, "crossfade_secs": 5}"#,
            "{}",
        ] {
            let settings = parse(text).expect("an old file is old, not corrupt");
            assert!(!settings.equalizer.auto_headroom, "{text}");
            assert_eq!(settings.version, CURRENT_VERSION);
        }
    }

    #[test]
    fn a_current_file_is_left_alone() {
        let settings = Settings {
            quality: QualityPreference::Low,
            replay_gain: ReplayGainMode::Album,
            replay_gain_pre_amp_db: 4.0,
            ..Settings::default()
        };
        let document = serde_json::to_value(&settings).unwrap();
        assert_eq!(migrate(document), Some(settings));
    }

    #[test]
    fn an_empty_object_migrates_to_the_defaults() {
        assert_eq!(parse("{}"), Some(Settings::default()));
    }

    #[test]
    fn a_document_that_is_not_an_object_is_corrupt() {
        assert_eq!(parse("null"), None);
        assert_eq!(parse("[]"), None);
        assert_eq!(parse("42"), None);
    }

    #[test]
    fn a_field_of_the_wrong_type_is_corrupt_not_old() {
        assert_eq!(parse(r#"{"version": 2, "quality": {"nested": 1}}"#), None);
        assert_eq!(parse(r#"{"version": 2, "restore_queue": "yes"}"#), None);
    }

    #[test]
    fn a_future_version_still_loads_the_fields_it_shares() {
        let settings = parse(r#"{"version": 99, "quality": "low", "crossfade_secs": 4}"#)
            .expect("a newer file is not corrupt");
        assert_eq!(settings.quality, QualityPreference::Low);
        // Rewritten at the version this build understands, so the next save is readable.
        assert_eq!(settings.version, CURRENT_VERSION);
    }

    /// v15 added `output_equalizers`. Every older file — including a real v14 one, with
    /// a custom equalizer and a device chosen, written before per-output profiles
    /// existed at all — has to land on an empty map: `equalizer` plays for every output
    /// exactly as it did, and nothing about which output was in use was ever recorded to
    /// build a profile from.
    #[test]
    fn a_real_v14_file_loads_with_no_output_profiles_and_keeps_everything_else() {
        let settings = parse(
            r#"{
                "version": 14,
                "quality": "lossless",
                "output_device": "Topping E30",
                "equalizer": {
                    "preset": "custom",
                    "custom": {"points": [
                        {"kind": "peak", "frequency_hz": 1000.0, "gain_db": 4.0, "q": 1.41, "enabled": true}
                    ]},
                    "preamp_db": -2.0,
                    "auto_headroom": true
                }
            }"#,
        )
        .expect("a v14 file is old, not corrupt");
        assert_eq!(settings.version, CURRENT_VERSION);
        assert!(settings.output_equalizers.is_empty());
        assert_eq!(settings.output_device, Some("Topping E30".to_string()));
        assert_eq!(settings.equalizer.preamp_db, -2.0);
        assert!(settings.equalizer.auto_headroom);
        assert_eq!(settings.equalizer.points().points[0].gain_db, 4.0);
    }

    /// v16 added `buffer_ahead`. Unlike every other field in this ladder, an older file
    /// does not land on the behaviour it already had — it lands on `Long`, same as a
    /// fresh install, because the owner asked for the change to reach his own existing
    /// installs too (D17), not only new ones.
    #[test]
    fn a_file_from_before_buffer_ahead_existed_gets_long_not_standard() {
        for text in [
            r#"{"version": 15, "output_device": "Topping E30"}"#,
            r#"{"version": 8, "crossfade_secs": 5}"#,
            "{}",
        ] {
            let settings = parse(text).expect("an old file is old, not corrupt");
            assert_eq!(settings.buffer_ahead, app_core::BufferAhead::Long, "{text}");
            assert_eq!(settings.version, CURRENT_VERSION);
        }
    }

    #[test]
    fn a_v16_file_keeps_the_buffer_ahead_it_stored() {
        let settings = parse(r#"{"version": 16, "buffer_ahead": "standard"}"#).unwrap();
        assert_eq!(settings.buffer_ahead, app_core::BufferAhead::Standard);
    }

    /// v18 added `autoplay`. Every older file has to land on `true`: unlike most of
    /// this ladder, this is the one case (alongside v16's `buffer_ahead`) where an
    /// upgrade is meant to change existing behaviour — a queue stopping at its end was
    /// never a choice, just what every earlier version did.
    #[test]
    fn a_file_from_before_autoplay_existed_gets_it_turned_on() {
        for text in [
            r#"{"version": 17, "audio_cache": {"enabled": true}}"#,
            r#"{"version": 8, "crossfade_secs": 5}"#,
            "{}",
        ] {
            let settings = parse(text).expect("an old file is old, not corrupt");
            assert!(settings.autoplay, "{text}");
            assert_eq!(settings.version, CURRENT_VERSION);
        }
    }

    #[test]
    fn a_v18_file_keeps_the_autoplay_choice_it_stored() {
        let settings = parse(r#"{"version": 18, "autoplay": false}"#).unwrap();
        assert!(!settings.autoplay);
    }

    /// F-4: a field a newer build wrote must survive running an older build. Before
    /// `Settings::extra`, `migrate`'s own doc comment claimed this already — it did
    /// not: `serde_json::from_value` silently dropped `future_field` and the next save
    /// from this build would have written a file without it.
    #[test]
    fn an_unknown_fields_future_field_round_trips_through_a_save() {
        let settings = parse(r#"{"version": 99, "future_field": 1}"#)
            .expect("a newer file is not corrupt, just ahead");
        assert_eq!(settings.version, CURRENT_VERSION);
        assert_eq!(settings.extra.get("future_field"), Some(&Value::from(1)));

        // The next save (e.g. the user changes the volume on the older build) must not
        // drop it — this is the downgrade-then-save scenario F-4 is about.
        let saved = serde_json::to_string(&settings).unwrap();
        assert!(
            saved.contains("\"future_field\":1"),
            "a save from the older build must keep the newer field: {saved}"
        );
        let reloaded = migrate(serde_json::from_str(&saved).unwrap()).unwrap();
        assert_eq!(
            reloaded.extra.get("future_field"),
            Some(&Value::from(1)),
            "and a later load by the newer build must still see it"
        );
    }

    #[test]
    fn migration_sanitizes_what_it_produces() {
        let settings = parse(r#"{"version": 1, "image_cache_mb": 0}"#).unwrap();
        assert_eq!(
            settings.image_cache_mb,
            crate::settings::IMAGE_CACHE_MB_CHOICES[0]
        );
    }
}
