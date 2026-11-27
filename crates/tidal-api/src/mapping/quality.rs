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

#[cfg(test)]
mod tests {
    use super::*;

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
