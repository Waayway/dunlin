use std::sync::Arc;

use app_core::{Quality, QualityPreference};

/// What `build_source` needs to offer a freshly fetched, fully spooled track up for
/// promotion into the local track cache (D17/phase 22b) once it has played enough —
/// bundled the same way [`super::Spool`] bundles the read-ahead pieces.
pub(crate) struct CacheWrite<'a> {
    pub cache: &'a Arc<audio_cache::AudioCache>,
    pub track_id: &'a str,
    pub quality: &'static str,
}

/// The tag a cache entry's quality is stored under — never a full `Debug` dump, so the
/// index stays a stable, hand-readable vocabulary across a future `Quality` variant
/// reorder.
pub(crate) fn quality_tag(quality: Quality) -> &'static str {
    match quality {
        Quality::Normal => "normal",
        Quality::High => "high",
        Quality::Lossless => "lossless",
        Quality::HiRes => "hi_res",
    }
}

/// The inverse of [`quality_tag`]; an unrecognised tag (a future build's cache entry,
/// read by an older one) reads as the lowest quality rather than failing the lookup.
pub(crate) fn tag_to_quality(tag: &str) -> Quality {
    match tag {
        "high" => Quality::High,
        "lossless" => Quality::Lossless,
        "hi_res" => Quality::HiRes,
        _ => Quality::Normal,
    }
}

/// Where each tag sits on the one scale `Quality`'s declaration order already is, for
/// comparing a cache entry's quality against what the setting now asks for.
fn quality_rank(quality: Quality) -> u8 {
    match quality {
        Quality::Normal => 0,
        Quality::High => 1,
        Quality::Lossless => 2,
        Quality::HiRes => 3,
    }
}

/// A cache hit is usable without the network only if it is at least as good as this —
/// otherwise the quality-replacement rule (`docs/audio-buffering.md`'s "Local cache"
/// section) applies: refetch and, once the new download earns it, replace the entry.
/// There is no per-track "what would TIDAL actually offer" to compare against without
/// asking the network (which is exactly what a hit must avoid), so this reads the
/// *preference* as the floor it promises at best.
pub(crate) fn minimum_quality(preference: QualityPreference) -> Quality {
    match preference {
        QualityPreference::Max => Quality::HiRes,
        QualityPreference::Lossless => Quality::Lossless,
        QualityPreference::High => Quality::High,
        QualityPreference::Low => Quality::Normal,
    }
}

/// Whether a cache entry at `cached` is good enough to use in place of a fresh resolve
/// asking for at least `minimum`.
pub(crate) fn cached_quality_is_sufficient(cached: Quality, minimum: Quality) -> bool {
    quality_rank(cached) >= quality_rank(minimum)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_round_trips_through_its_tag() {
        for quality in [
            Quality::Normal,
            Quality::High,
            Quality::Lossless,
            Quality::HiRes,
        ] {
            assert_eq!(tag_to_quality(quality_tag(quality)), quality);
        }
    }

    #[test]
    fn an_unrecognised_tag_reads_as_the_lowest_quality() {
        assert_eq!(tag_to_quality("not-a-real-tag"), Quality::Normal);
    }

    #[test]
    fn a_cached_quality_at_or_above_the_minimum_is_sufficient() {
        assert!(cached_quality_is_sufficient(
            Quality::Lossless,
            Quality::Lossless
        ));
        assert!(cached_quality_is_sufficient(
            Quality::HiRes,
            Quality::Lossless
        ));
        assert!(!cached_quality_is_sufficient(
            Quality::High,
            Quality::Lossless
        ));
    }

    #[test]
    fn every_preference_has_a_minimum_quality() {
        assert_eq!(minimum_quality(QualityPreference::Max), Quality::HiRes);
        assert_eq!(
            minimum_quality(QualityPreference::Lossless),
            Quality::Lossless
        );
        assert_eq!(minimum_quality(QualityPreference::High), Quality::High);
        assert_eq!(minimum_quality(QualityPreference::Low), Quality::Normal);
    }
}
