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
/// - **2** — today: `replay_gain` is the three-way [`app_core::ReplayGainMode`] and
///   `output_rate_policy` exists.
pub const CURRENT_VERSION: u32 = 2;

/// Upgrades a parsed settings document to [`CURRENT_VERSION`] and deserialises it.
///
/// Returns `None` only when the document is not an object at all (`"null"`, `"[]"`, a
/// bare number) or when a field holds a type no version of this file ever used — i.e.
/// when the file is corrupt rather than merely old. A field this build does not know is
/// kept and ignored, so downgrading does not lose it.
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

#[cfg(test)]
mod tests {
    use app_core::{OutputRatePolicy, QualityPreference, ReplayGainMode};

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

    #[test]
    fn migration_sanitizes_what_it_produces() {
        let settings = parse(r#"{"version": 1, "image_cache_mb": 0}"#).unwrap();
        assert_eq!(
            settings.image_cache_mb,
            crate::settings::IMAGE_CACHE_MB_CHOICES[0]
        );
    }
}
