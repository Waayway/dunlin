use serde::{Deserialize, Serialize};

/// An opaque, stable identifier for an audio output: a desktop device name as `cpal`
/// reports it (never the literal "default" — the engine resolves that to the real
/// device first, so a key still means the same physical output after the system
/// default moves) or, on Android, a string Kotlin builds from the `AudioManager` route
/// (`"bluetooth:<product name>"`, `"usb:<name>"`, `"wired"`, `"speaker"`).
///
/// A newtype rather than a bare `String` so a settings map keyed by one cannot be
/// confused with one keyed by a device's *display* label (which can repeat, e.g. two
/// identically named USB DACs) or a track/artist id from an unrelated map.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OutputKey(String);

impl OutputKey {
    pub fn new(key: impl Into<String>) -> Self {
        Self(key.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for OutputKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_json_as_a_plain_string() {
        let key = OutputKey::new("Topping E30");
        let text = serde_json::to_string(&key).unwrap();
        assert_eq!(text, "\"Topping E30\"");
        assert_eq!(serde_json::from_str::<OutputKey>(&text).unwrap(), key);
    }

    #[test]
    fn works_as_a_json_object_key() {
        let mut map = std::collections::BTreeMap::new();
        map.insert(OutputKey::new("wired"), 1);
        let text = serde_json::to_string(&map).unwrap();
        assert_eq!(text, "{\"wired\":1}");
    }
}
