use app_core::Quality;

/// `Quality` as the stable name the `plays` table stores.
///
/// Spelled out rather than derived from `Quality::badge_label` on purpose: the badge is
/// a display string that is free to change, while a column value written to a user's
/// database is not.
pub fn to_column(quality: Quality) -> &'static str {
    match quality {
        Quality::Normal => "NORMAL",
        Quality::High => "HIGH",
        Quality::Lossless => "LOSSLESS",
        Quality::HiRes => "HI_RES",
    }
}

/// The inverse. Anything unrecognised (a row from a newer version) reads back as
/// `Lossless`, the common case, rather than failing the query.
pub fn from_column(value: &str) -> Quality {
    match value {
        "NORMAL" => Quality::Normal,
        "HIGH" => Quality::High,
        "HI_RES" => Quality::HiRes,
        _ => Quality::Lossless,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_quality_round_trips() {
        for quality in [
            Quality::Normal,
            Quality::High,
            Quality::Lossless,
            Quality::HiRes,
        ] {
            assert_eq!(from_column(to_column(quality)), quality);
        }
    }

    #[test]
    fn an_unknown_name_reads_back_as_lossless() {
        assert_eq!(from_column("DOLBY_ATMOS"), Quality::Lossless);
        assert_eq!(from_column(""), Quality::Lossless);
    }
}
