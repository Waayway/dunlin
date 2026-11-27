use app_core::Quality;

/// Maps a tidlers `audioQuality` wire string (`"LOW"`, `"HIGH"`, `"LOSSLESS"`,
/// `"HI_RES_LOSSLESS"`) to our `Quality`. An unrecognized tier (TIDAL has added new
/// ones before) falls back to `Normal` rather than failing the whole response.
pub fn map_quality(raw: &str) -> Quality {
    match raw {
        "LOW" => Quality::Normal,
        "HIGH" => Quality::High,
        "LOSSLESS" => Quality::Lossless,
        "HI_RES" | "HI_RES_LOSSLESS" => Quality::HiRes,
        other => {
            tracing::debug!(quality = other, "unrecognized audio quality tier");
            Quality::Normal
        }
    }
}

/// The reverse of [`map_quality`]: the wire string TIDAL expects back in a playback
/// report's `actualQuality` field for a given `app-core` tier.
pub fn quality_to_wire(quality: Quality) -> &'static str {
    match quality {
        Quality::Normal => "LOW",
        Quality::High => "HIGH",
        Quality::Lossless => "LOSSLESS",
        Quality::HiRes => "HI_RES_LOSSLESS",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_to_wire_round_trips_through_map_quality() {
        for quality in [
            Quality::Normal,
            Quality::High,
            Quality::Lossless,
            Quality::HiRes,
        ] {
            assert_eq!(map_quality(quality_to_wire(quality)), quality);
        }
    }

    #[test]
    fn maps_every_known_tier() {
        assert_eq!(map_quality("LOW"), Quality::Normal);
        assert_eq!(map_quality("HIGH"), Quality::High);
        assert_eq!(map_quality("LOSSLESS"), Quality::Lossless);
        assert_eq!(map_quality("HI_RES_LOSSLESS"), Quality::HiRes);
        assert_eq!(map_quality("HI_RES"), Quality::HiRes);
    }

    #[test]
    fn unknown_tier_defaults_to_normal() {
        assert_eq!(map_quality("DOLBY_ATMOS"), Quality::Normal);
        assert_eq!(map_quality(""), Quality::Normal);
    }
}
