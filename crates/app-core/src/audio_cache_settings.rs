use serde::{Deserialize, Serialize};

/// How much disk the local track cache (D17/phase 22b) may use. A size choice rather
/// than a free-form number, same reason `IMAGE_CACHE_MB_CHOICES` is a fixed list: the
/// sizes that matter are an order of magnitude apart, so a slider with four stops is
/// both simpler to show and impossible to mistype into something silly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioCacheLimit {
    OneGb,
    #[default]
    FiveGb,
    TenGb,
    TwentyGb,
}

impl AudioCacheLimit {
    /// The order the settings page shows the choices in.
    pub const ALL: [Self; 4] = [Self::OneGb, Self::FiveGb, Self::TenGb, Self::TwentyGb];

    pub fn label(self) -> &'static str {
        match self {
            Self::OneGb => "1 GB",
            Self::FiveGb => "5 GB",
            Self::TenGb => "10 GB",
            Self::TwentyGb => "20 GB",
        }
    }

    pub fn bytes(self) -> u64 {
        let gb = match self {
            Self::OneGb => 1,
            Self::FiveGb => 5,
            Self::TenGb => 10,
            Self::TwentyGb => 20,
        };
        gb * 1024 * 1024 * 1024
    }
}

/// The local track cache setting (D17/phase 22b): off by default, since caching played
/// music is against TIDAL's terms and is the owner's own, informed reversal of that for
/// builds he makes himself — see `docs/plans/2026-11-29-decisions-log.md` D17. Turning
/// it on keeps a complete copy of every track played to completion (or past halfway) in
/// the app's private storage, up to `limit`, replayed from disk with no network needed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AudioCacheSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub limit: AudioCacheLimit,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_has_a_distinct_label() {
        let labels: Vec<_> = AudioCacheLimit::ALL.iter().map(|l| l.label()).collect();
        for (i, a) in labels.iter().enumerate() {
            for (j, b) in labels.iter().enumerate() {
                assert!(i == j || a != b);
            }
        }
    }

    #[test]
    fn the_byte_sizes_grow_with_each_choice() {
        let bytes: Vec<_> = AudioCacheLimit::ALL.iter().map(|l| l.bytes()).collect();
        assert!(bytes.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(AudioCacheLimit::FiveGb.bytes(), 5 * 1024 * 1024 * 1024);
    }

    #[test]
    fn off_and_five_gb_by_default() {
        let settings = AudioCacheSettings::default();
        assert!(!settings.enabled);
        assert_eq!(settings.limit, AudioCacheLimit::FiveGb);
    }
}
