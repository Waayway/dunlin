/// Parses the leading `YYYY` out of a tidlers `releaseDate` (`"YYYY-MM-DD"`). `None`
/// for anything that does not start with a 4-digit year, which is preferable to
/// failing the whole album/track mapping over a cosmetic field.
pub fn parse_release_year(date: &str) -> Option<u16> {
    date.split('-').next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_year_out_of_a_full_date() {
        assert_eq!(parse_release_year("2024-06-21"), Some(2024));
    }

    #[test]
    fn malformed_dates_are_none_not_an_error() {
        assert_eq!(parse_release_year(""), None);
        assert_eq!(parse_release_year("not-a-date"), None);
    }
}
